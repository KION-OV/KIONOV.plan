# ENT-01 · Einrichtung im Wohnhaus am Hang

## Das Haus über alle Geschosse

`KIONOV-Raumentwurf.cmd --wohnhaus-h1 --cpu` öffnet den synthetischen Entwurf mit Erdgeschoss, Küchentür und Schnitt. Unter **Schnitte → Treppenhaus** steht eine zweite, an den oberen Lauf gebundene Achse bereit. Der Einzelversuch mit der Küche bleibt über `--kuechentuer` erreichbar.

Das Raumprogramm umfasst im Keller Werkstatt, Vorrat, Waschküche, Kellerflur, Hobbyraum und Lagerraum. Im Obergeschoss liegen zwei Kinderzimmer, Familienbad, Flur, Bibliothek und Arbeitszimmer. Die Erschließung folgt zwei geraden Läufen mit je 17 Steigungen, 1 m Breite und 4,32 m Lauflänge. Deckungsgleiche Läufe sind nur bei gleicher Richtung und Breite sowie ausreichendem Abstand zwischen allen überlappenden Tritten möglich. Der Entwurf rechnet mit einer angenommenen Konstruktionshöhe von 200 mm und einer freien Zielhöhe von 2,10 m. Dies sind Modellannahmen ohne baurechtliche oder statische Freigabe.

Im Möbeldialog **Ganzes Geschoss → Alle Geschosse** wählen oder „Richte das ganze Haus ein“ bzw. „Arreda tutta la casa“ eingeben. Fehlende Möbel werden nach Nutzung ergänzt. Die Suche vergleicht neue Wege mit dem vorherigen Stand bei 60 cm Wegbreite. Bereits vorhandene Möbel und ihre Einstellungen bleiben erhalten. Treppenantritt und Austritt werden in die Wegeprüfung aufgenommen. Die vorhandenen Befehle für ein einzelnes Geschoss bleiben unverändert.

Der Rust-Fall `hanghaus_gesamt_geschosswechsel_treppe_und_versatz` wechselt ins OG, versetzt die Küchenwand im EG, liest das Haus aus einer KPLAN-Datei und prüft die Rücknahme.

Am 17. Dezember 2026 bestand dieser Einzeltest unter Windows. Im UG stehen 13 Möbel, im EG 19 einschließlich der beiden vorab gesetzten Küchenobjekte und im OG 16. Alle vorgesehenen Stücke fanden Platz. Für enge Sitzgruppen prüft die Suche auch kompaktere Katalogmaße und seitlich versetzte Tische. Bei erneutem Auftrag blieb die Möbelliste gleich. Im Debug-Lauf dauerte der Modellaufbau rund 403 ms, der Wandversatz rund 18 ms. Beide Zeiten betreffen die Modelloperation ohne Bildschirmaufbau. Der Hinweis „Anschlüsse prüfen“ bleibt nach dem Versatz bestehen. Der Desktop-Einstieg dieser Fassung und durchgängige Wege über Raumgrenzen hinweg sind noch offen.

## Übergang von Eichenparkett zu Feinsteinzeug

Am 17. Dezember 2026 lieferte das lokal laufende Modell im synthetischen Test nach rund 21 Sekunden ein Edelstahlprofil und den Prüfpunkt „Feuchtebeanspruchung prüfen“. Die Zeit umfasst auch den Modellstart. Das ist ein beobachteter Einzelfall. Der Schnitt zeichnet die Breite an der fertigen Oberfläche. Der Mengenauszug nennt Türkennung, Länge und die zugeordneten Flächen.

Über `KIONOV-Raumentwurf.cmd --kuechentuer --cpu` öffnen. **Anschlüsse → Bodenübergang** zeigt Kork 10 mm, Edelstahl 20 mm und Messing 20 mm. „Bodenübergang Edelstahl“ verwendet dieselbe Operation. Die Gesamtfläche bleibt konstant. Bei 900 mm Öffnungsbreite belegt der 20-mm-Streifen 0,018 m². Die beiden angrenzenden Beläge verlieren jeweils 0,009 m². Der Streifen liegt in der Wandachse und folgt der Tür.

**Lokale KI mitführen** oder „Bodenübergang ausarbeiten“ startet die Profilwahl im Hintergrund. An die lokale Laufzeit gehen Materialkategorien, Öffnungsbreite und Belagstärke. Weder Projektbezeichnung noch Zeichnung werden im Auftrag mitgeschickt. Die Antwort kann nur ein Profil und einen Prüfpunkt auswählen oder die Entscheidung offenlassen. Bei einem geänderten Wand- oder Türbezug wird die spätere Antwort verworfen. Ein neuer Versatz im selben Geschoss aktualisiert die laufende Ausarbeitung. Handwahl, Stoppen und Rücknahme beenden die Automatik. Der Profilstand bleibt in der Projektdatei erhalten. Der Automatikmodus wird beim Öffnen nicht gestartet.

`hanghaus_bodenprofil_durchgehend` prüft Flächenbilanz, Wandversatz, veraltete Antwort, Speicherung und Rücknahme. Mit `KIONOV_TEST_BODEN_KI=1` wird zusätzlich das lokal installierte Modell angefragt. Ein Profil ist ein Entwurf der bündigen Oberfläche. Fugenbreite, Untergrund, Feuchte, Einbauhöhe und Befestigung sind vor Ausführung fachlich zu klären.

## Steckdose für den umgestellten Kühlschrank

`KIONOV-Raumentwurf.cmd --kuehlschrank --cpu` startet den Türfall mit Schnitt durch die Kühlschranksteckdose. Aus dem Türfall führt **Anschlüsse → Kühlschrank → Schnitt durch Steckdose** zur selben Ansicht. „Kühlschrank anschließen“ plant den Abgang bzw. richtet ihn erneut auf das vorhandene Gerät aus. „Schnitt durch den Kühlschrank“ legt den Schnitt auf die Steckdose. Italienische Kurzbefehle sind „Collega il frigorifero“ und „Sezione frigorifero“.

Im synthetischen EG ergibt der Test `hanghaus_kuechentuer_und_wandversatz` für die drei Türbreiten eine eigene Steckdose #20 an Wand #2 mit 6,72 m Leitung ab Verteiler #1. Bei wiederholtem Aufruf entsteht kein Duplikat. Nach 400 mm Wandversatz bleibt der Bezug erhalten. Der 900-mm-Fall liest die Zuordnung auch aus der gespeicherten KPLAN-Datei zurück. Die gemeinsame Rücknahme stellt Möbel, Netz und Zeichnung wieder her.

Das Beispiel verwendet 20 mm Rückfuge, 350 mm Steckdosenhöhe über dem Möbelbezug und eine obere Trasse 150 mm unter der lichten Decke. Das sind frei gewählte Annahmen im Entwurfsmodell. Anschlusswert, Verlegeart, Zugänglichkeit, Schutz, Kollisionsfreiheit und Dimensionierung sind fachlich offen. Nur ein eindeutiger Verteiler im selben Raum wird automatisch verwendet. Änderungen an verzweigten Abgängen müssen im Netz bearbeitet werden.

## Tür mit eingerichteter Küche

Direktstart mit der umgeplanten 90-cm-Tür und Schnitt durch die Öffnung über `KIONOV-Raumentwurf.cmd --kuechentuer --cpu`. Im synthetischen EG bleibt die 2.700-mm-Zeile erhalten. Spüle und Steckdose rücken um 175 mm, das Bücherregal um 850 mm. Der Kühlschrank wechselt seinen Stellplatz. Das Verkleinern des Auszugsschranks wird in diesem Fall nicht benötigt.

Über `KIONOV-Raumentwurf.cmd --kuechenwand --cpu` das EG öffnen. **Anschlüsse → Küchentür** bietet 800, 850 oder 900 mm Öffnungsbreite bei 2.100 mm Höhe. Lokal funktionieren „Küchentür 90 cm“ und „Porta cucina 90 cm“ sowie die entsprechenden Breiten 85 und 80 cm. Die Automatik verwendet das Wandende vor dem ersten Modul. Sie prüft beide Öffnungsrichtungen und mehrere Abstände zum Wandende.

Der Entwurf lässt Spüle und Gerätenische gleich breit. Wenn die ursprüngliche Zeile zu lang ist, verkleinert die Werkstatt ein nachfolgendes Auszugsmodul in 50-mm-Schritten bis mindestens 450 mm Restbreite und erzeugt die Bauteile neu. Die Suche prüft den Kühlschrank, die Türbewegung, Fronten und Wege in der Küche bei 60 cm Wegbreite. Änderungen an fixierten Möbeln sind gesperrt. Steckdose, Spülenanschlüsse und ihre eigenen senkrechten Leitungsabschnitte folgen der Zeile. Übergabepunkte bleiben stehen. Tür, Sturz, Möbel und Netz lassen sich zusammen zurücknehmen.

Anschließend „Verschiebe die Wand zwischen Küche und Wohnen im EG um 40 cm Richtung Küche“ ausführen. Im Test `hanghaus_kuechentuer_und_wandversatz` werden Menüoperation, lokaler Auftrag, Wandversatz und Rücknahme am selben Gebäude verglichen. Die Breiten sind Modellöffnungen. Lichte Durchgänge, barrierefreie Nutzung, bauliche Zulässigkeit, Sturztragfähigkeit und Anschluss des Kühlschranks sind separat zu prüfen.

## Innenfenster über der Zeile

1. `KIONOV-Raumentwurf.cmd --kuechenwand --cpu` öffnen. Im EG die Wand zwischen Küche und Wohnen wählen. Unter **Anschlüsse → Innenfenster** die fünf Maße prüfen und **Fenster einsetzen** wählen. Alternativ lokal „Innenfenster über der Arbeitsplatte“ eingeben.
2. Der Entwurf beginnt am Ende der Gerätenische. Die Öffnung misst 900 × 800 mm bei 1.250 mm Brüstung. Der 100 mm starke Kern erhält einen 1.200 × 200 mm großen Sturzbereich mit je 150 mm Auflager. Die 0,024 m³ erscheinen getrennt vom übrigen Kern. Der Sturz ist statisch ungeprüft. Die 30 mm Mindestabstand zur Arbeitsplatte sind eine Entwurfsvorgabe dieses Werkzeugs.
3. „Schnitt durch das Innenfenster“ ausführen. Die Schnittachse gehört zum Fenster. Bei „Verschiebe die Wand zwischen Küche und Wohnen im EG um 40 cm Richtung Küche“ bleiben Bezug und Geschoss erhalten.
4. Über **Fenster ändern** oder „Innenfenster Breite 80 cm“ die Öffnung symmetrisch zur Mitte verkleinern. Weitere lokale Befehle sind „Innenfenster Höhe 75 cm“, „Innenfenster Brüstung 130 cm“, „Innenfenster Sturzhöhe 180 mm“ und „Innenfenster Auflager 160 mm“. Bei mehreren Fenstern zuerst das gewünschte Fenster auswählen.
5. Speichern und wieder öffnen. Im laufenden Entwurf vor dem Schließen lassen sich Maßänderung, Versatz und Einsetzen einzeln zurücknehmen. Der Rust-Fall `hanghaus_innenfenster_mit_zeile_und_sturz` vergleicht manuelle und lokale Änderungen und liest das gespeicherte Fenster wieder ein.

Die Automatik benötigt eine freie, geschichtete Innenwand und eine über die Steckdose zugeordnete Zeile. Sie prüft Einbauraum, Rahmen, Auflager und Leitungen. Sie dimensioniert keine tragenden Bauteile. Lokale Befehle verwenden keine externe KI.

## Fixierte Küche und versetzte Anschlüsse

Über `KIONOV-Raumentwurf.cmd --kuechenwand --cpu` den eingerichteten Fall öffnen. Die Küchenzeile fixieren und die Wand 9 manuell um 400 mm Richtung Wohnen verschieben. Auch wenn der Schrank an seinem bisherigen Platz bleiben kann, passen Steckdose, Trinkwasser und Abwasser danach nicht mehr zur Schrankrückseite. In der Anschlusswahl zeigen rote Ausrufezeichen die betroffenen Punkte. Mit der Maus über dem Menüeintrag oder dem roten Anschlusspunkt im Schnitt erscheint der Grund. Rückgängig stellt die ursprüngliche Zuordnung wieder her.

Der lokale raumbezogene Auftrag „Verschiebe die Wand zwischen Küche und Wohnen im EG um 40 cm Richtung Wohnen“ bricht bei neuen Anschlusskonflikten vor der Übernahme ab. Das Testmodell für `hanghaus_fixierte_zeile_versatz_von_der_wand_weg` enthält nur die fixierte Zeile, um diesen Fall unabhängig von anderen Stellplatzproblemen nachzuweisen. Der Test vergleicht Zeichnung, Netz, Möbel und Verlauf nach abgelehntem Auftrag. Er prüft die manuelle Verschiebung, alle drei Meldungen nach erneutem Laden der .kplan-Datei sowie Rücknahme und Wiederholung.

Die Ausrichtung an der Steckdose speichert die Kennung der Zeile zusammen mit ihrer Position. Vorhandene Projekte ohne diese Kennung erhalten sie durch erneutes Ausrichten. Die Spülenbezüge entstehen beim Anschließen. Im Leitungsnetz entfernt **Möbelbezug lösen** die Zuordnung zum Schrank und erhält die Wandbindung. Bei einer neuen Zuordnung darf dieselbe Zeile nicht gleichzeitig an zwei Steckdosen gebunden sein.

Die Prüfung verwendet die parametrierten Module, die 20-mm-Rückfuge, die Anschlusshöhen und 50 mm seitlichen Abstand der Punktmitte zur Modulgrenze. Abweichungen zur Rückseite ab 1 mm werden gemeldet. Diese Werte sind Modellannahmen. Ein Anschlusspunkt innerhalb des Moduls belegt weder die Montierbarkeit eines Geräts noch den Platz für einen Stecker oder Siphon.

Am 17. Dezember 2026 bestanden 1.280 Release-Tests, 68 blieben ausgenommen. Die Fensterprobe `Anschlusskonflikt` bei 1280 × 720 zeigte den roten Punkt im Schnitt und die rote Warnung am Menü. Die drei überlappenden Bewegungsmaße erscheinen jetzt als „3 × 400 mm“ am Planrand. Beim Zeigen auf den neuen Möbelmittelpunkt erscheint während der acht Sekunden langen Anzeige der Einzelwert. Der lokale Start im CPU-Modus ergab ein reagierendes Fenster. Die Mausbedienung zum Lösen des Möbelbezugs und die GPU wurden nicht separat geprüft.

## Anschlusswahl im geteilten Plan

Im Hanghaus über dem Grundriss **Anschlüsse** öffnen und **Abwasser** mit der angezeigten Nummer wählen. Danach zeigt das Menü den aktuellen Anschluss. Bei wenig Platz ist es mit **A–A** beschriftet. Über **Wandmitte** zur Mitte der Trennwand zurückkehren. Die Nummer unterscheidet mehrere Anschlüsse desselben Mediums. Ohne Auswahl verwendet das Menü die an A–A gebundene Wand. Eine ausdrücklich gewählte andere Wand hat Vorrang.

Für den lokalen Auftrag „Schnitt durch den Abwasseranschluss“ eingeben. Alternativ funktionieren „Schnitt durch den Trinkwasseranschluss“ und „Schnitt durch die Steckdose“. Mehrdeutige Zuordnungen erfordern die Auswahl im Menü. Beim laufenden Zeichenschritt bleibt der Schnitt unverändert.

Anschließend „Verschiebe die Wand zwischen Küche und Wohnen im EG um 40 cm Richtung Küche“ eingeben. Der Schnitt folgt dem Anschluss. Die erste Rücknahme setzt die Wand mit Möbeln und Leitungen zurück, die zweite den Schnitt. Der lokale Test `hanghaus_anschlussschnitt_und_wandauftrag` prüft diese Reihenfolge im Gespräch und die Wiederverwendung des neuen Schnittbilds. `hanghaus_anschlussmenue_und_auftrag` bedient das Menü mit simulierten Mausereignissen bei 1280 × 720 und 1440 × 900.

Bei A–A und B–B verschieben sich die grafischen Endmarken in den sichtbaren Grundriss. Das gilt auch bei starkem Zoom und umgekehrter Schnittrichtung. Bei weniger als 55 Bildschirmpunkten nutzbarer Länge bleibt nur das sichtbare Linienstück. Die Bearbeitungsgriffe im Schnitteditor und die im Modell gespeicherten Endpunkte bleiben an ihren tatsächlichen Positionen.

Am 17. Dezember 2026 bestanden 1.278 Release-Tests, 68 blieben ausgenommen. Zehn einzelne Release-Aufrufe von `hanghaus_anschlussschnitt_und_wandauftrag` ergaben vom Einstellen des lokalen Wandauftrags bis zum neuen Schnittbild 2,61 bis 3,75 ms, Median 3,38 ms. Das gilt für das synthetische Hanghaus ohne Bildschirmdarstellung, Mikrofon und externes Modell. In jedem Lauf lieferten 100 weitere Abrufe dasselbe Schnittbild aus dem Zwischenspeicher. In der CPU-Fensterprobe bei 1280 × 720 waren beide Endmarken von A–A, beide Richtungspfeile und der aktive Anschluss „Abwasser #15“ sichtbar.

## Rohrkörper und Schnittwahl

Das Hanghaus über `KIONOV-Raumentwurf.cmd --kuechenwand --cpu` öffnen. Im EG die Trennwand zwischen Küche und Wohnen auswählen. Unter **Querschnitt** die Wandmitte oder einen der Anschlüsse wählen. **Abwasser** legt die Schnittlinie durch den Auslass am Spülenschrank. **Trinkwasser** zeigt den zweiten Auslass. Ein Klick auf das Punktsymbol im Schnitt öffnet das Leitungsnetz. Bei runden Querschnitten ändert **Ø außen** beide Abmessungen zusammen. Bestehende unterschiedliche Breiten und Höhen bleiben getrennt editierbar und werden als Ellipse dargestellt.

Der Schnitt speichert Wandkennung und Netzpunkt. Bei einer Verschiebung der Küchenwand um 400 mm folgt die Schnittmitte dem Anschlusspunkt. Der benannte Schnitt behält seinen eigenen Bezug. Wird die Bindung an die Wand gelöst, kann der Bezug fehlen. Der letzte Schnittstand bleibt dann erhalten.

Die 3D-Ansicht und die Schnitte verwenden je gerader Strecke einen geschlossenen Körper mit 16 Seiten und ebenen Endflächen. In der Einzelgeschossansicht erscheinen nur Strecken mit beiden Punkten im Geschoss. Bei einem geschossübergreifenden Strang ins Gesamtmodell wechseln. Die Kontur zeigt das Außenmaß. Die geraden Abschnitte überlappen sich am Bogen. Rohrwandstärken, Fittings, Dämmungen und Durchführungen sind nicht konstruiert. Die Vorgaben 25 und 100 mm sind synthetische Außenmaße.

Die Öffnungsprüfung erfasst die Projektion eines geraden Rohrs zwischen zwei an dieselbe Wand gebundenen Punkten in der Wandebene. Bei einer senkrechten elliptischen Leitung zählt vorsorglich die größere Halbachse. Bei den freien Bodenstrecken bleibt die Hindernisprüfung offen. Der Test mit 10 mm Achsabstand zur Laibung weist 25 mm Außendurchmesser zurück und lässt 16 mm geometrisch passieren. Zusätzliche Montageabstände sind nicht eingerechnet.

Die Tests unter `hanghaus_rohr_` prüfen den schrägen Körper, die Projektion an Öffnungen, den seitlichen Schnitt bei 10 und 13 mm Abstand von der 25-mm-Achse, das 3D-Modell vor und nach Versatz, den Geschosswechsel, die Rücknahme und den gespeicherten Schnittbezug.

Am 17. Dezember 2026 bestanden 1.275 Release-Tests, 68 blieben ausgenommen. Die Fensterprobe `Abwasserschnitt` zeigte die blauen Leitungen in A–A. In der geteilten Ansicht bei 1280 × 720 lagen die Endmarken der verlängerten Schnittlinie im Grundriss außerhalb des Bildausschnitts. Der Test ruft die Schnittaktion direkt auf. Mausklick im Menü, GPU und große Sanitärnetze sind noch offen. Das Startskript öffnet zunächst wie bisher die Wandmitte.

## Spüle und Leitungsachsen

Das Beispiel `KIONOV-Raumentwurf.cmd --kuechenwand --cpu` enthält zwei synthetische Übergabepunkte und eine angeschlossene Spüle. Den vorbereiteten Wandauftrag senden oder die Wand im EG um 400 mm nach rechts bewegen. Der Ausgangspunkt jeder bodennahen Strecke bleibt stehen. Der Bogen und der Auslass folgen Wand 9. Die elektrische Summe wird separat ausgewiesen.

| Größe | Ausgangslage | Nach Versatz |
|---|---:|---:|
| Horizontale Strecke je Medium | 1.600 mm | 1.200 mm |
| Höhenverlust zum Abwasserübergabepunkt | 32 mm | 32 mm |
| Gefälle der schrägen Ablaufachse | 2,00 % | 2,67 % |
| Seitliche Abstände zur Spülenmitte | je 100 mm | 60 und 140 mm |

Für einen eigenen Entwurf im Leitungsnetz pro Medium eine freie Zentrale im selben Geschoss vorsehen. Der Abwasserpunkt muss tiefer als der Bogen am Fertigfußboden liegen. Eine Wand mit genau einem Spülenmodul und 20 mm Rückfuge auswählen. **Spüle anschließen** anklicken oder denselben Auftrag eingeben. Die Aktion legt beide Verbindungen gemeinsam an. Bei mehrdeutigen Übergaben, bereits vorhandenen Entnahmestellen an der Wand oder unzulässiger Ablaufhöhe bleibt das Netz unverändert. Im Netzeditor lassen sich auch einzelne Sanitärbögen und Entnahmestellen an eine Wand binden oder davon lösen.

Die Modulmitte folgt aus der aktuellen Fachfolge, den Breiten und der Drehung der Zeile. Die seitliche Ausweichbewegung des Möbelpaars berücksichtigt 50 mm Randabstand zur Modulgrenze. Im Schnitt erscheinen getroffene Trinkwasserachsen türkis, Abwasserachsen blau und elektrische Achsen orange. Schnitt A–A liegt an der Steckdose. Zum Prüfen der Spüle eine Schnittlinie durch den jeweiligen Auslass legen.

Die Höhen von 550 und 450 mm über Fertigfußboden, die Anordnung der beiden Bögen auf Höhe des Fertigfußbodens und die Achsabstände sind Entwurfsannahmen. Die Verbindungen zu den festen Punkten sind direkte Achsen ohne Hindernisumfahrung. Rohrdurchmesser, Verlegetiefe, Siphon, Platzbedarf, zulässige Gefälle, Warmwasser und konkrete Anschlussmaße bleiben fachlich zu klären. Die Angaben sind keine Montagefreigabe.

Am 17. Dezember 2026 bestanden 1.269 Release-Tests, 68 blieben ausgenommen. `hanghaus_spuele_anschluss_als_eine_aenderung` prüft den Textauftrag, den Abbruch ohne passenden Gegenpunkt, die Fließrichtung, die Ausweichbewegung und zwei Schnitte durch die Sanitärpunkte. `hanghaus_spuele_fenster_unterkante` prüft eine Brüstung bei 500 und 1.400 mm. `hanghaus_bogen_versatz_und_oeffnung` prüft auch die Wiederherstellung des erweiterten Netzes aus der Projektdatei. Die Fensterprobe bei 1280 × 720 und der lokale Start im CPU-Modus zeigten den Einstieg mit Grundriss und Schnitt A–A. Die neue Wandaktion wurde nicht separat per Maus geprüft.

## Küchenzeile an der Steckdose

`KIONOV-Raumentwurf.cmd --kuechenwand --cpu` öffnet den synthetischen Fall bereits ausgerichtet. Gegenüber der automatischen Ersteinrichtung an Außenwand 2 steht die 2,70 m lange Zeile hier an Innenwand 9. Für eigene Versuche eine Wand mit einer gebundenen Steckdose auswählen und **Küche ausrichten** verwenden oder „Küche an diese Wand“ eingeben. Auf der Steckdosenseite muss eine bewegliche Zeile mit genau einer Gerätenische stehen. Bei uneindeutiger Auswahl, unpassender Höhe oder fixierter Zeile bleibt die Einrichtung unverändert.

Den vorbereiteten Auftrag für 40 cm Versatz Richtung Küche senden oder Wand 9 manuell um 400 mm in positiver X-Richtung verschieben. Im Beispiel verschiebt sich die Zeile zusätzlich um −40 mm in Y, der Kühlschrank um −340 mm. Die Steckdose liegt damit 40 mm neben der Mitte von Modul 02 und innerhalb der 600 mm breiten Nische. Die Rückfuge beträgt 20 mm. Rückgängig setzt Wand, Einrichtung und Leitungen zusammen zurück.

Die Suche variiert die Zeile um höchstens 25 cm und den Kühlschrank um höchstens 120 cm entlang derselben Wand in Zentimeterschritten. Sie prüft bis zu zwölf geometrisch passende Kombinationen auf Zugänglichkeit. Ein ungelöster Konflikt bedeutet daher nicht, dass es keine Lösung gibt. Die 50 mm seitlicher Mindestabstand der Dosenmitte zum Nischenrand sind eine Modellannahme. Gerätehülle, Stecker, Leitungsradien und Vorgaben des Herstellers vor Ausführung separat prüfen.

`hanghaus_zeile_an_steckdose` prüft Rückfuge, Dosenlage, Möbelkonstruktion und Rücknahme. `hanghaus_zeile_auftrag_und_fixierung` vergleicht direkte Ausrichtung und Textauftrag sowie den Schutz der fixierten Zeile. `hanghaus_versatz_eingerichtet` vergleicht den Wandversatz von Hand mit dem lokalen Agentenauftrag einschließlich beider Möbel, des Netzes und der Rücknahme.

Am 17. Dezember 2026 bestanden im Windows-Release 1.267 Tests, 68 blieben ausgenommen. Die Fensterprobe bei 1280 × 720 zeigte die Zeile und den Kühlschrank an Wand 9 sowie den verknüpften Schnitt. Der lokale Start über das Startskript im CPU-Modus ergab ein reagierendes Fenster. Die Schaltfläche wurde nicht separat per Maus geprüft. GPU, externe Modelle und reale Geräte bleiben offen.

## Schichtanschlüsse beim Wandversatz

Der Schnitt berücksichtigt gespeicherte symmetrische Innenwände auch unterhalb von 165 mm. Vor der Korrektur fand `hanghaus_leitung_schnitt` keine der beiden Putzlagen. Der Test misst die Breiten der tatsächlich gezeichneten Flächen und des dazwischenliegenden Kerns im Arbeitsschnitt sowie in der Planausgabe vor dem Versatz, danach und nach Rücknahme. Bei der Gesamtansicht auf 1280 × 720 sind die 10-mm-Schichten kleiner als ein Bildschirmpixel. Zum visuellen Prüfen in den Schnitt zoomen.

Für Wand 9 wird im Küchenbeispiel ein Aufbau von 10 mm Innenputz, 100 mm Mauerwerk und 10 mm Innenputz auf der Rohdecke angenommen. Die Materialien stammen aus der lokalen Beispielbibliothek. Diese Vorgabe betrifft nur den synthetischen Einstieg. Die Dicke der Wand bleibt bei 120 mm.

Der Bericht zeigt die projizierte Deckung jeder Lage in cm², zuerst am Kopf und dann am Fuß. Die Reihenfolge entspricht Putz A, Kern und Putz B. Die Konturen folgen den Wandanschlüssen. Bei der Überlagerung mit der Platte werden Treppenöffnungen abgezogen. Die Höhenlage gegenüber der Unterkante der Decke wird getrennt ausgewiesen. Nach 400 mm Versatz Richtung Küche ergeben sich oben und unten jeweils 386,9 / 3869,5 / 386,9 cm².

Bei einem Putzüberstand gibt die Rückmeldung die betroffene Seite, die fehlende Fläche und den ersten betroffenen Abschnitt ab Wandanfang an. Verliert der zuvor vollständig gedeckte Kern am Fuß oder bei bündigem Wandkopf seine Deckung, unterbleibt die Einzelverschiebung. Bereits vorhandene Fehlstellen werden gemeldet. Die Prüfung umfasst explizit gespeicherte symmetrische Innenwände. Ein fehlender oder nicht auswertbarer Schichtaufbau liefert keinen geometrischen Nachweis.

`hanghaus_schichten_plattenrand` verschiebt die Wand an zwei synthetische Plattenränder. Die erste Lage lässt 5 mm Putz überstehen, die zweite schneidet den Kern mittig. `hanghaus_schichten_kopf_fuss` vergleicht Schichtflächen mit dem Materialauszug. `hanghaus_bodenwechsel_3d_und_materialliste` prüft die Höhen und Volumina der drei 3D-Körper. `hanghaus_versatz_eingerichtet` vergleicht den lokalen Auftrag mit dem manuellen Vorgang. Die parallelen Prüfungen sind lokale Rust-Berechnungen. Lastabtrag, Fugenbemessung und Herstellervorgaben sind offen.

## Grundriss und Küchenquerschnitt

`KIONOV-Raumentwurf.cmd --kuechenwand --cpu` öffnet links das EG und rechts den an Wand 9 gebundenen Schnitt A–A. Den vorbereiteten lokalen Auftrag senden. Alternativ die Wand im EG um 400 mm nach rechts verschieben. In beiden Fällen muss der senkrechte Anschluss im Schnitt mitwandern. Ein Klick auf das kleine orange Quadrat an der Wand im EG öffnet den Netzeditor. Bogen und Steckdose liegen auf unterschiedlichen Höhen. Die Möbelkonturen stammen aus den geschlossenen 3D-Möbeln einschließlich der vom Schnitt getroffenen inneren Teile.

Die Linien stellen elektrische Achsen innerhalb der Schnittebene dar. Eine querende Achse erscheint als Punkt im Kreis. Die Symbole haben eine feste Zeichengröße. Abmessungen von Dosen, Kabeln und Schutzrohren lassen sich daraus nicht ablesen. Die Ansicht zeigt die geschnittenen Möbelkanten ohne verdeckte Ansichten, Füllungen oder Fertigungsfreigabe.

Die Tests `hanghaus_leitung_schnitt` und `hanghaus_leitung_aus_schnitt_oeffnen` prüfen die 80 cm lange senkrechte Strecke, die beiden Höhen, den Versatz, Rücknahme, den Zeichnungscache und den Klick ins Netz. `leitungsachse_endlich_und_schraeg` kontrolliert die Begrenzung auf die Schnittlinie und die interpolierte Höhe. `hanghaus_moebelschnitt_aus_modell` prüft den Wegfall der Kanten beim Entfernen der Einrichtung.

## Beläge aus dem Raumbuch

Im Beispiel `KIONOV-Raumentwurf.cmd --kuechenwand --cpu` ist die Küche mit Feinsteinzeug belegt, der Wohnbereich mit Eichenparkett und der Flur mit Naturstein. Im **Raumbuch** lässt sich das Feld **Bodenbelag** ändern. Gleiche Bezeichnungen werden geschossweise zusammengefasst. Die detaillierte 3D-Ansicht nutzt für Eichenparkett oder Parkett, Feinsteinzeug oder Fliesen, Naturstein und Beton je eine schematische Farbe. Andere Namen bleiben in der Liste erhalten und verwenden in 3D die Standardfarbe.

Die Materialliste weist die Teilmengen im Herkunftsfeld der Belagsposition aus. Im EG steht die Gesamtfläche nur einmal unter P-02, Schicht 1. Bei 400 mm Versatz Richtung Küche ergeben sich folgende Flächen für das gesamte EG.

| Belag | Vorher in m² | Nachher in m² |
|---|---:|---:|
| Eichenparkett | 60,5796 | 62,1274 |
| Feinsteinzeug | 20,1456 | 18,5978 |
| Naturstein | 17,7435 | 17,7435 |

Die Mengen beruhen auf dem Verschnitt der tatsächlichen freien Bodenfläche mit den Raumgrenzen bis zur Wandachse. Türschwellen werden dort geteilt. Nicht zugeordnete Restflächen erscheinen als **Offen**. Bei widersprüchlicher Aufteilung bleibt die Gesamtmenge erhalten und die Materialliste fordert zur Prüfung auf. Die Belagdicke ist einheitlich je Platte. Die Verschiebung der Materialgrenze um 1,548 m² umfasst auch den Bereich zwischen altem und neuem Wandfuß. Sie darf nicht zu den unten genannten Änderungen der freien Fläche addiert werden.

`hanghaus_belag_raumwechsel` prüft Mengen, Geschosswechsel, Speichern, erneutes Laden und Rücknahme. `hanghaus_bodenwechsel_3d_und_materialliste` summiert die farblich getrennten Dreiecke und vergleicht jede Materialmenge mit der Liste.

## Bodenaufbau und Wandkopf

Im Beispiel unten Wand 9 von Hand um 400 mm nach rechts versetzen oder den vorbereiteten lokalen Auftrag senden. Plus bezeichnet die neu belegte Fläche am bisherigen Wandfuß, Minus die entfallende am neuen Wandfuß. Das sind geometrische Änderungen des Planstands. Verschnitt, Wiederverwendung und tatsächliche Abbrucharbeiten sind separat zu ermitteln.

| EG, Versatz zur Küche | Belag neu / entfällt | Estrich und Trittschalldämmung jeweils neu / entfällt |
|---|---|---|
| Wand auf Rohdecke | 0,464 / 0,464 m² | 0,464 / 0,464 m² |
| Gleiche Wand mit 900 mm breiter Tür | 0,356 / 0,356 m² | 0,356 / 0,356 m² |
| Wand ohne Tür auf Estrich | 0,464 / 0,464 m² | 0,000 / 0,000 m² |

Der Test `hanghaus_bodenwechsel` prüft die beiden Belagskanten im 2 m langen Querschnitt durch die Wandmitte. Die Aussparung wandert von 940–1060 mm auf 1340–1460 mm. `hanghaus_bodenwechsel_3d_und_materialliste` vergleicht die horizontalen Belagsdreiecke mit Position P-02, Schicht 1, vor dem Versatz, danach und nach Rücknahme.

„UK Decke bündig“ vergleicht die Modellhöhe mit der Unterkante der darüberliegenden Platte. Ein negatives Maß bezeichnet einen Spalt, ein positives eine Überschneidung. Der Hinweis ersetzt keine Prüfung von Bewegungsfugen, Befestigungen oder Tragfähigkeit. Für mehr als 512 Wände pro Geschoss wird der synchrone Bodenvergleich übersprungen. Die reguläre Materialliste bleibt verfügbar.

## Steckdose an der Trennwand

Bei 720 × 640 wechseln die Höhen auf die linke Seite der Markierung. Im erneuten Fensterlauf ist die zweizeilige Legende vollständig sichtbar und die Nummer 2 liegt unterhalb des Bogens. In der geteilten Ansicht des gesamten Hauses bleiben bei dieser Breite nur einzelne Raumstempel sichtbar. Bei 1280 × 720 sind die Namen von Küche und Wohnen vor der Schnittlinie lesbar.

Im Netzgrundriss teilen sich Bogen 4 und Steckdose 6 eine Position. Die Höhen 1,15 m und 0,35 m sind einzeln anklickbar. Ein wiederholter Klick im Modus **Auswahl** auf die gemeinsame Markierung wechselt zwischen den Punkten. Im lokalen Fensterlauf bei 1280 × 720 und 100 % Skalierung sind beide Höhen getrennt lesbar. Die Steckdose bleibt ausgewählt. Ihr elektrischer Anschlusswert ist bewusst offen.

Im Verzeichnis `Plan-Rust` startet `KIONOV-Raumentwurf.cmd --kuechenwand --cpu` das eingerichtete Beispiel mit einem synthetischen Stromkreis. Die Eingabe ist vorbereitet. „Senden“ bewegt die Wand Richtung Küche. Der lokale Auftrag zeigt die Flächen und die geänderte Leitungslänge. Strg+Z nimmt die Änderung gemeinsam zurück.

Im Arbeitsbereich **Leitungsnetze** einen elektrischen Bogen, eine Steckdose oder einen Schalter an einer Wandseite platzieren und **An Wand … binden** wählen. Der Punkt muss bis auf 15 cm an der Wandoberfläche liegen. Bei mehrdeutiger Zuordnung oder einem Punkt auf der Achse zuerst die Position korrigieren. Über **Wandbindung lösen** lässt sich der Punkt wieder frei setzen. Änderungen mit **Netz übernehmen** ins Modell schreiben.

Die Bindung speichert die Wandkennung, Seite und Station ab dem ursprünglichen Wandanfang. Die Höhe über Fertigfußboden bleibt gleich. Die Öffnungsbreite bleibt vorsorglich über die ganze Höhe frei. Eine fehlende Wand, eine unklare Richtung oder eine Leitung unter 1 mm verhindert die Übernahme. Vor dem Löschen einer gebundenen Wand die zugehörigen Anschlüsse lösen.

Beim Referenzversatz folgen die Steckdose in 35 cm Höhe und zwei Bögen in 115 cm Höhe der Wand um 40 cm. Der Verteiler bleibt stehen. Der rechtwinklige Zulauf verkürzt sich von 1,60 auf 1,20 m. Entlang der Wand bleiben 0,65 m und nach unten 0,80 m erhalten. Zusammen ergibt das 3,05 → 2,65 m geometrische Modelllänge. Die Ausführung mit Installationszonen, Biegeradien, Reserven und elektrischer Bemessung bleibt offen.

`hanghaus_bogen_versatz_und_oeffnung` prüft das Einsetzen eines 40 cm breiten Fensters zwischen den Bögen. Bei 80 cm Brüstung und 70 cm Fensterhöhe trifft die Leitung die Öffnung. Die Änderung bleibt aus. Bei 140 cm Brüstung ist der Weg frei. Ein Versatz um 175 cm über den Verteiler hinaus wird abgelehnt. Die Prüfung verwendet die Leitungsachse in der Wandebene zwischen zwei gebundenen Punkten mit mindestens einem Bogen. Der separate Prüffall `hanghaus_steckdose_leitung_und_ruecknahme` erhält die direkte Verbindung ohne Bögen.

**Prüfstand vom 17. Dezember 2026.** [Netztests](../../src/netze/wand/tests.rs) und [Hand- und Agentenvergleich](../../src/begleitung/gespraech/raumbezug/tests.rs) prüfen die veränderte Strecke, Wandseite bei Achsumkehr, Konflikte, Projektdatei und Rücknahme. Im Release-Lauf bestanden 1.253 Tests, 0 Fehler, 68 ausgenommen. Die Windows-Fensterprobe mit 1280 und 720 Pixeln Breite bei 100 % zeigte im Bild `Wandsteckdose` Wand 9, Station 2040 mm und die Funktion zum Lösen. Der Anschlusswert des Beispiels fehlt und bleibt als Prüfhinweis sichtbar. Bei 720 Pixeln ist die Legende rechts gekürzt. Der neue lokale Start wurde im CPU-Modus geprüft.

## Trennwand zwischen Küche und Wohnen

Im [Raumentwurf](../../KIONOV-Raumentwurf.cmd) den vorbereiteten Text durch einen der beiden lokalen Aufträge ersetzen. Beide Beispiele beginnen im unveränderten Modell.

- „Verschiebe die Wand zwischen Küche und Wohnen im EG um 40 cm Richtung Küche.“
- „Sposta la parete tra cucina e soggiorno al piano terra di 400 mm verso il soggiorno.“

Der Befehl benötigt eine eindeutige gemeinsame Wand, eine positive Länge mit Einheit und einen der beiden Räume als Richtung. Das Gespräch meldet Wandnummer und Raumflächen. Strg+Z nimmt die Änderung im normalen Projektverlauf zurück. Die lokale Erkennung unterstützt die beschriebene Satzform. Für den Test wurden Texteingaben verwendet.

| Zielraum | Küche vorher / nachher | Wohnen vorher / nachher |
|---|---|---|
| Küche | 13,23 / 11,68 m² | 31,58 / 33,13 m² |
| Wohnen | 13,23 / 14,77 m² | 31,58 / 30,04 m² |

Die [Tests](../../src/begleitung/gespraech/raumbezug/tests.rs) vergleichen Wand 9 mit der manuellen CAD-Operation. In der Variante mit mittiger Tür wandert die 90-cm-Öffnung mit. Das im OG angefangene Wandsegment behält seinen Startpunkt. In einer getrennten Variante mit automatischer Einrichtung bewegt sich der Kühlschrank 40 cm mit der Wand und weicht zusätzlich 34 cm entlang der Wand aus. Grundriss und sämtliche Möbel stimmen zwischen lokaler Anweisung und Handbearbeitung überein. Bei blockierten Möbeln bricht der lokale Auftrag vor der Übernahme ab. Das manuelle Werkzeug kann Konflikte zur Nacharbeit stehen lassen.

Für die direkte Leitung gilt die Prüfung oben. Schichtanschlüsse und der Vergleich der abgeleiteten Ausgaben bleiben für diesen Versatz offen.

**Prüfstand für `e765716`.** Der Windows-Release-Lauf im gesamten Workspace ergab 1.251 bestandene Tests, 0 Fehler und 68 ausgenommene Tests. Der lokale Start über `KIONOV-Raumentwurf.cmd --cpu` öffnete ein reagierendes Fenster. Die Aufträge wurden im Rust-Bedientest über die Gesprächswarteschlange geprüft. Mikrofon, externe Modelle und GPU waren nicht Teil dieser Prüfung.

## Küchenwand um 40 cm verschieben

17. Dezember 2026 · [Bedienung](../../KIONOV-Moebel.cmd) · [Nachführung](../../src/moebel/planung/nachfuehren.rs) · [Test](../../src/moebel/tests.rs)

Im automatisch eingerichteten EG steht die Zeile an Außenwand 2. Beim Verschieben der Wand nach außen bleibt die Zeile mit 20 mm Abstand an der Wand. Der Mittelpunkt wandert von X 10,51 auf 10,91 m. Nach Rücknahme und Verschieben nach innen liegt er bei X 10,11 m. Der Kühlschrank rückt zusätzlich um 34 cm in Y-Richtung. Im selben Test bleiben zwei Betten, Duschtasse und Waschtisch als Konflikte sichtbar. Ein freier Küchenzugang reicht nicht zur Freigabe des gesamten Geschosses.

Die Zuordnung erfolgt geometrisch für automatisch platzierte Küchenzeilen und Kühlschränke mit der planmäßigen Rückfuge von 20 mm. Die bisherige Wand muss eindeutig sein und die gesamte Rückseite abdecken. Der Versatz muss senkrecht zur Wand liegen und zwischen 1 mm und 1,20 m betragen. Fixierte Möbel bleiben am Ort. Eine geänderte Wandstärke, eine Drehung oder ein Versatz entlang der Achse löst diese Bindung nicht aus.

Für die gemeinsame Innenwand zwischen Küche und Wohnen gilt der separate Prüffall oben.

**Prüfstand für `b7914e1`.** Der Release-Lauf unter Windows mit `cargo test --workspace --locked --offline --release -- --test-threads=3 --quiet` bestand mit 1.248 Tests, 0 Fehlern und 68 ausgenommenen Tests. Beide Bewegungsrichtungen wurden einschließlich Speichern und Wiederöffnen als `.kplan` sowie Rücknahme geprüft. Die fixierte Zeile behielt beim Versatz nach außen ihre Position. Der lokale Start mit `KIONOV-Moebel.cmd --cpu` ergab ein reagierendes CAD-Fenster. Keine GPU- oder Live-Kontoabnahme.

## Ein Fach gezielt teilen

1. Im [Hanghaus](../../KIONOV-Schrank-3D.cmd) den vorbereiteten Auftrag „In dieser Spalte vier Regalböden und drei Schubladen unten“ senden. Dann „Schublade 2 Griff Knopf und Auszugsweg 45 Prozent“ und „Regalboden 3 Rücksprung 4 cm“ eingeben. Die Nummerierung beginnt unten.
2. Die zweite Schublade in 3D anklicken. Alternativ unter **Einzelteile** die Nummer wählen. Unter **Teil ändern** die Aktion **Darüber kopieren** wählen. Die Vorschau zeigt vier Schubladen. Beide mittleren haben jetzt den Knopf und den kürzeren Auszugsweg. **Übernehmen** speichert den Entwurf. Die Spaltenvorgaben gelten weiterhin für die beiden äußeren Schubladen.
3. Den dritten Regalboden wählen und unter **Teil ändern** die Aktion **Darunter einfügen** wählen. Der neue dritte Boden hat die normale Tiefe. Der bisherige dritte Boden behält als vierter seine Höhe und 40 mm Rücksprung.
4. Im Dialog ändern die Aufträge das Modell direkt. Mit „Möbel zurück“ oder „Annulla modifica mobile“ jeden Schritt getrennt zurücknehmen.

| Aktion | Deutsch | Italiano |
|---|---|---|
| In 3D auf die Front zeigen | Kopiere diese Schublade nach oben. | Copia questo cassetto sopra. |
| Mit Nummer kopieren | Kopiere die zweite Schublade nach oben. | Copia il secondo cassetto sopra. |
| Neues Teil mit Vorgaben der Spalte | Regalboden 3 darunter einfügen. | Il terzo ripiano inserisci sotto. |
| Unterhalb kopieren | Kopiere den dritten Regalboden nach unten. | Copia il terzo ripiano sotto. |
| Ein Teil entfernen | Entferne die zweite Schublade. | Elimina il secondo cassetto. |

Die neue Fuge halbiert die Höhe der gewählten Schublade. Beim Regal halbiert die neue Achse den Abstand zwischen den benachbarten Achsen oder bis zur Fachgrenze. Die neue Position wird relativ zur Höhe in Tausendsteln gespeichert. Kopieren übernimmt die individuellen Einstellungen, Einfügen nutzt die Vorgaben der Spalte. Alle übrigen Achsen und Fugen bleiben an ihrem Bezug. Das Löschen einer Schublade entfernt bevorzugt die obere freie Fuge, sonst die untere freie Fuge. Sind beide fixiert, zuerst eine davon auf **Relativ** stellen. Die letzte Schublade lässt sich nur über die Aufteilung der Spalte ändern. Pro Gruppe sind bis zu zwölf Teile möglich. Bei zu wenig Platz bleibt das Modell unverändert.

### Prüfung der Einzelteiländerungen am 16. Dezember 2026

16 gezielte Tests bestanden. Beim Klicktest mit 1440 × 900, 1280 × 720 und 720 × 640 entsprach der direkt übernommene Entwurf exakt dem Dialogergebnis. Weitere Prüfungen umfassten die zusätzliche Plattenzahl, unveränderte Bezugsmaße, das Wiederöffnen der Projektdatei, die Höchstzahl, zu wenig Platz, veraltete Zeigeziele und falsche oder erweiterte Modellantworten.

In `schrank_reihen_astra_live` arbeitete Astra über das gewählte CAD-Konto zwei synthetische Textaufträge nacheinander ab, jeweils mit paralleler Planung und Kontrolle. Die deutsche Kopie der zweiten Schublade dauerte 4,42 Sekunden, der italienische Auftrag für einen neuen Boden unterhalb von Boden 3 dauerte 5,06 Sekunden. Modellstände und getrennte Rücknahmen stimmten mit der lokalen Referenz überein. Geschoss, Auswahl und begonnener Wandzug im OG blieben erhalten.

In `schrank_reihen_audio` fehlte bei der ersten deutschen Aufnahme der Zeitpunkt für „Schublade“. Nach der Ergänzung vorangestellter Verben lieferte die lokale Erkennung 1.060 ms auf Deutsch und 1.090 ms auf Italienisch. Die Erkennung der synthetischen Aufnahmen dauerte 4,16 und 2,71 Sekunden. Trotz des Wechsels auf die dritte Front wurde jeweils die zweite kopiert. Die separate lokale Ausrichtung des vorgegebenen Transkripts stimmte innerhalb von 350 ms überein. Keine Aufnahme mit dem Mikrofon und kein Versand von Audiodaten.

## Rückwand teilen

Im [3D-Schrank](../../KIONOV-Schrank-3D.cmd) den vorbereiteten Auftrag für vier Regalböden und drei Schubladen senden. Dann mit „Plattenstärken Korpus 22 mm und Rückwand 8 mm und Front 20 mm und Regalböden 25 mm“ den Teststand herstellen.

Unter **Platten → Rückwand teilen** eine Platte je Spalte wählen oder rechts daneben die Trennwände einzeln anklicken. Die Zahlen zählen von links. **Für Garnica** und **Für WISA** suchen die kleinste Zahl von Stößen für das jeweilige Referenzformat. **Übernehmen** ändert das 3D-Möbel. **Einteilig** entfernt alle Stöße. Per Dialog geht es direkt mit „Rückwand nach Spalte eins und zwei teilen“, „Rückwand je Spalte“ oder „Rückwand einteilig“. Auf Italienisch funktionieren „Dividi lo schienale dopo la colonna uno e due“, „Schienale per colonna“ und „Schienale intero“.

Für den Referenzfall im Dialog

1. „Teile die Rückwand für Garnica.“ Oder „Dividi lo schienale per Garnica.“ Ein Stoß nach Spalte 1 ergibt 603,67 und 1.196,33 mm. Die Werkstatt rundet die gemeinsame Stoßposition auf 604 mm. Die zweite Platte ist damit 1.196 mm breit. Die lichte Breite, Schubladen und Anschläge bleiben gleich.
2. „Werkstattkopie mit Korpus Garnica und offenen Trägern Garnica und Sichtkanten 1 mm vorbereiten.“ Erst dieser Auftrag belegt die Teile der Kopie mit einer Produktreferenz. Im OG weiterzeichnen.
3. „Vorbereitete Kopie öffnen.“ Die beiden Rückwandteile sind nach ihrer jeweiligen ersten Spalte benannt. **Möbel zurück** im Plan nimmt die Änderung am Original zurück.

**Grenzen der Berechnung**. Die Höhe liegt in Faserrichtung. CAD prüft das hinterlegte Format mit 10 mm Besäumung pro Rand und die Nenndicke. Bei gleich vielen Stößen bevorzugt CAD die Lösung mit der kleinsten Maximalbreite. Änderungen am Möbel führen die gewählten Trennwände mit. Danach die Formatwahl bei Bedarf wiederholen. Die automatische Suche wählt keine neuen Materialstärken und optimiert keinen Gesamtverschnitt. Auflage und Befestigung am Stoß, Toleranzen, Lieferbarkeit und Fertigungsfreigabe bleiben offen. Ältere Projekte öffnen mit einteiligen Rückwänden.

**Prüfung am 16. Dezember 2026**. Die 24 gezielten Tests bestanden einschließlich der Teilung über alle 35 Korpusvorlagen, Eingriff in die Spaltenfolge, erneutes Öffnen der Projektdatei, veränderter Agentenantwort und Klickpfad bei 1440 × 900 und 1280 × 720. Der separate Live-Test `schrank_rueckwand_astra_live` schickte zwei synthetische Textaufträge an das in CAD gewählte ChatGPT-Konto. Die deutsche Teilung dauerte 4,51 Sekunden und der italienische Auftrag für die Werkstattkopie 4,53 Sekunden, jeweils mit paralleler Planung und Kontrolle. Ergebnis wie im lokalen Test mit 37 Teilen, zehn Rohplatten, keinem fehlenden Träger und keinem zu großen Teil. Beim gezielten Zurücknehmen blieb der im OG begonnene Wandzug erhalten. Das Mikrofon war nicht Teil des Tests.

**Windows und Regression für `7298549`**. Debug und Release bestanden je 1.225 Tests im Workspace, davon 1.111 in CAD und 114 in den Bibliotheken. 66 gesonderte Tests waren jeweils ausgenommen. Der Offline-Test der Roadmap bestand bei fünf Fensterbreiten. Der erste native CPU-Lauf bei 1920 × 1200 zeigte die richtige Werkstattkopie, sprang im letzten Prüfschritt zur Hausübersicht und verfehlte den Sessel. Beim zweiten Lauf mit unveränderter Anwendung gelang auch die Auswahl des verschobenen Sessels. Ursache des ersten Kamerawechsels ungeklärt. Der lokale Nachweis liegt unter `target/Sprachzeiger/0.9.9-Haus-21/Messung.json`. Der reguläre Windows-Einstieg über `KIONOV-Schrank-3D.cmd` öffnete ein reagierendes Fenster. Keine neue GPU- oder Linux-Prüfung.

## Zuschnitt vorbereiten und weiterzeichnen

Im [Hanghaus](../../KIONOV-Schrank-3D.cmd) den vorbereiteten Auftrag für vier Regalböden und drei Schubladen senden. Unter **Platten → Zuschnitt vorbereiten** berechnet CAD die Kopie des zuletzt übernommenen Schranks. Der Plan bleibt bedienbar. Nicht übernommene Änderungen zuerst speichern oder verwerfen. Mit **Werkstattkopie** lässt sich wie bisher auch der aktuelle Entwurf direkt im Editor öffnen.

Für den Test mit Kanten und Herstellerplatte in den Dialog eingeben

1. „Plattenstärken Korpus 22 mm und Rückwand 8 mm und Front 20 mm und Regalböden 25 mm.“
2. „Werkstattkopie mit Korpus Garnica und Sichtkanten 1 mm vorbereiten.“ Auf Italienisch funktioniert „Prepara copia in falegnameria con scocca Garnica e bordi a vista 1 mm.“
3. Im OG weiterzeichnen. Die Statuszeile meldet Raum, Möbel, Teile, Rohplatten, fehlende Träger und zu große Teile. **Zuschnitt öffnen** oder „Vorbereitete Kopie öffnen“ zeigt die Plattenaufteilung. „Vorbereitete Kopie verwerfen“ entfernt nur die Kopie. Die italienischen Befehle lauten „Apri copia preparata“ und „Scarta copia preparata“.

**Einordnung des Ergebnisses**. Im Referenzfall passen 36 Teile rechnerisch auf sieben Rohplatten. Der Korpus belegt sieben Teile mit Garnica. Für 29 Teile ist der Träger offen. Hier rechnet CAD zunächst mit dem freien Plattenformat. Die tatsächliche Bestellung hängt von den noch zu wählenden Produkten, Dekoren und Formaten ab. Die Prüfung umfasst keine CNC-Freigabe.

**Gültigkeit**. Pro geöffnetem Projekt steht eine vorbereitete Kopie im Arbeitsspeicher zur Verfügung. Beim Projektwechsel oder Schließen entfällt sie. Die Kopie lässt sich erst nach dem Öffnen als Werkstattmappe speichern. Eine Änderung am Original einschließlich Position oder Drehung sperrt das Öffnen. Nach vollständiger Rücknahme kann derselbe Stand wieder verwendet werden. Um einen neuen Stand zu berechnen, die alte Kopie verwerfen und neu beauftragen. Eine bereits geöffnete Werkstattbearbeitung wird nicht überschrieben.

### Offene Träger ergänzen

Unter **Zuschnitt** zeigt CAD für WISA und Garnica an, wie viele offene Teile auf das jeweilige Referenzformat passen. Ein Klick weist diesen Teilen das Produkt zu. **Zurück** nimmt die Zuordnung gemeinsam zurück. Bereits belegte Teile und von Hand eingetragene Träger wie MDF bleiben unverändert. Die Prüfung berücksichtigt Kanten, Faserrichtung, Randbesäumung und Nenndicken im lokalen Katalog. Freie Formate gelten für Teile ohne Herstellerbindung. Die Sägefuge gilt bei der Aufteilung aller Rohplatten.

Für dieselbe Aktion im Dialog statt Schritt 2 „Werkstattkopie mit Korpus Garnica und offenen Trägern Garnica und Sichtkanten 1 mm vorbereiten“ oder „Prepara copia in falegnameria con scocca Garnica e supporti mancanti Garnica e bordi a vista 1 mm“ eingeben. Der Korpus wird zuerst belegt. Von den 29 verbleibenden Teilen passen weitere 28 auf die hinterlegte Garnica-Platte. Die Rückwand benötigt ein anderes Format oder eine eigene Teilung. Der Vorschlag umfasst jetzt neun Rohplatten einschließlich einer freien Platte für die Rückwand. Die Anzeige „0 zu groß“ bezieht sich auf die aktuell eingesetzten Formate und schließt offene Träger nicht aus.

**Prüfung am 16. Dezember 2026**. Im ersten Test `schrank_vorbereitung_astra_live` übernahm Astra im gewählten CAD-Konto zwei synthetische Aufträge mit paralleler Planung und Kontrolle. Die deutsche Änderung der Plattenstärken dauerte 5,88 Sekunden, die italienische Beauftragung der Kopie 3,12 Sekunden. Die lokale Berechnung lieferte dieselbe Aufteilung wie der direkte Ablauf. Der Test setzte im OG den nächsten Wandpunkt und prüfte nach dem Öffnen und der Rücknahme der Plattenänderung das Geschoss, die Auswahl und den laufenden Zeichenvorgang. Die Aufträge wurden als Text eingespeist.

Im zweiten Live-Test mit zusätzlicher Zuordnung offener Träger dauerte die deutsche Änderung 3,61 Sekunden und der italienische Auftrag 3,68 Sekunden. Ergebnis im H1-Modell waren 35 zugeordnete Teile und eine offene Rückwand. Diese Einzelmessungen erlauben keine Aussage über typische Antwortzeiten. Die Zuordnung prüft keine Verfügbarkeit oder Eignung für das konkrete Möbel.

**Regression für d458f24**. Je 1.105 Tests im Hauptprogramm und 114 in den Bibliotheken bestanden in Debug und Release. 65 Sondertests standardmäßig ausgenommen. Die Fensterprüfung bei 1440 × 900 und 1280 × 720 belegte 18 der 19 Teile des Dreitürers ohne Schubladen per Klick und nahm die Zuordnung wieder zurück. Im Windows-Test bei 1920 × 1200 mit Schubladen, Korpus Garnica und Sichtkanten 1 mm zeigte die Werkstatt 28 passende Teile für Garnica und keines für WISA unter den 29 offenen Teilen. Der Start über `KIONOV-Schrank-3D.cmd` öffnete die CAD-Anwendung im CPU-Modus. Die Offline-Roadmap wurde in Edge bei fünf Breiten geprüft. Keine neue Prüfung von GPU, Linux, Mikrofon oder CNC.

## Spalten, Anschläge und Griffe spiegeln

Im [Dreitürer im Hanghaus](../../KIONOV-Schrank-3D.cmd) ist die mittlere Spalte gewählt. Den vorbereiteten Auftrag für vier Regalböden und drei Schubladen senden. Unter **Spalte → …** stehen vier neue Aktionen. Die Vorschau im Eigenschaftenbereich lässt sich vor der Übernahme weiterbearbeiten. Ein Dialogauftrag wirkt direkt auf den zuletzt übernommenen Stand.

| Aktion | Beispiel im Dialog |
|---|---|
| Einzelne Spalte spiegeln | „Spiegle diese Spalte.“ |
| Ganze Aufteilung spiegeln | „Spiegle den ganzen Schrank.“ oder „Specchia tutto l’armadio.“ |
| Gespiegelte Kopie links | „Duplica questa colonna speculare a sinistra.“ |
| Gespiegelte Kopie rechts mit fester Breite | „Dupliziere diese Spalte gespiegelt nach rechts und lichte Breite 360 mm.“ |

Der Schrank bleibt an seinem Stellplatz. Eine linke Tür öffnet nach der Spiegelung rechts. Ein Griff bei 25 % sitzt danach bei 75 %. Das gilt auch für abweichende Griffpositionen einzelner Auszüge. Mittige und automatisch geführte Griffe bleiben automatisch geführt. Schubladen, Fugenhöhen, Regalböden, Rücksprünge und Auszugswege bleiben ihrer Spalte zugeordnet. Beim Einfügen teilen sich variable Spalten die verbleibende lichte Breite. Maximal zehn Spalten sind möglich.

**Am Beispiel ausprobieren**. Erst rechts mit 360 mm kopieren, danach den ganzen Schrank spiegeln. Die ausgewählte Kopie wandert von Position 3 nach 2. „In dieser Spalte Freiraum?“ prüft die Öffnung. „Möbel zurück“ nimmt jeweils einen Schritt zurück. Eine bereits geöffnete Werkstattkopie ist unabhängig. Für den neuen Stand nach der Übernahme eine neue Kopie anlegen.

**Prüfung am 16. Dezember 2026**. Der Geometrietest vergleicht bei allen 35 Schrank- und Regalvorlagen die 3D-Eckpunkte der Dreiecke und ihre Farben mit dem rechnerischen Spiegelbild. Er prüft die geschlossene Ansicht und jede Spalte einzeln geöffnet mit ungleichen Breitenanteilen. Die numerische Toleranz beträgt 10⁻⁷ mm und beschreibt ausschließlich den Vergleich im Programm. Zweimaliges Spiegeln muss den ursprünglichen Parametersatz wiederherstellen. Der Fenstertest bedient das Menü bei 1280 × 720 und 1440 × 900. Der deutsch-italienische H1-Ablauf vergleicht den Agentenauftrag mit der lokalen Ausführung und prüft nach jedem Schritt Zeichnung, Auswahl und begonnenen Linienzug im OG.

**Ergebnisse für 37a1ef6**. Debug und Release jeweils 1.100 bestandene Tests im Hauptprogramm und 114 in den Bibliotheken. Keine Fehler, 64 standardmäßig ausgenommene Tests. Roadmap offline in Edge bei fünf Breiten geprüft.

- Die gesonderte Astra-Probe `schrank_spiegel_astra_live` führte die Spiegelkopie mit 360 mm und die italienische Spiegelung in 4,17 und 4,37 Sekunden aus. Planung und Kontrolle arbeiteten je Auftrag parallel. Vier Regalböden, drei Schubladen und die feste Breite blieben erhalten. Die Öffnungsprüfung ergab 403 mm Überstand ohne erkannten Konflikt. Beide Rücknahmen entsprachen dem lokalen Durchlauf.
- `schrank_wandregal_astra_live` prüfte zusätzlich die Wand mit Ziegelkern 250 mm, die mittige Öffnung 900 mm und den geometrischen Anschluss an die 220-mm-Decke. Das 85 cm mitverschobene Bücherregal erhielt über den lokal transkribierten synthetischen Satz „In questa colonna, tre ripiani“ drei Böden bei 480 mm lichter Breite. Die Tragfähigkeit wurde nicht nachgewiesen.
- Der Windows-Test `--gpu-treffer --sprachzeiger --schrank-3d --cpu` bei 1920 × 1200 zeigte die mittlere Tür nach dem Spiegeln mit Anschlag links und die Griffe bei 75 statt 25 %. Nach Rücknahme folgten Schublade 2 mit Knopf und 45 % Auszug, Plattenstärken und die Werkstattkopie mit 36 Teilen. Der reguläre Start über `KIONOV-Schrank-3D.cmd` öffnete ein reagierendes Fenster. Keine neue GPU-, Linux-, Mikrofon- oder Fertigungsprüfung.

## Vom Bibliotheksmöbel in die Werkstatt

1. [Dreitürer im Hanghaus öffnen](../../KIONOV-Schrank-3D.cmd) und den vorbereiteten Auftrag senden. Die Mitte enthält danach vier Regalböden und drei Schubladen. Für ein kürzeres Brett „Den dritten Regalboden Rücksprung 4 cm“ eingeben.
2. „Plattenstärken Korpus 22 mm und Rückwand 8 mm und Front 20 mm und Regalböden 25 mm“ eingeben. Alternativ die Stärken oben im Eigenschaftenbereich unter **Platten** festlegen.
3. **Werkstattkopie** öffnet einen eigenständigen Entwurf aus den momentan sichtbaren Einstellungen. Der gleiche Einstieg steht in der [3D-Bibliothek](../../KIONOV-Moebel-3D.cmd) bei den Korpusmöbeln bereit. Über **Material** kann man einen Träger für die angezeigte Gruppe und Stärke setzen. Die Einzelbearbeitung darunter bleibt möglich.
4. **Sichtkanten 1 mm** trägt am ganzen Möbel die Kanten der Fronten umlaufend und an den Seiten, Trennwänden sowie Böden vorne ein. Teile mit eingetragenen Kanten, geänderter Dickenachse, Rückwand und Schubkasteninnenteile bleiben ausgenommen. Die Fertigmaße bleiben bestehen. Die Kanten reduzieren das Rohmaß.
5. Unter **Zuschnitt** offene Teile und Formate prüfen. **Werkstattmappe** speichert unter anderem die bearbeitbare Vorlage, Stückliste, Rohplattenaufteilung, DXF je Teil und den Modellvergleich. Vor dem Verlassen speichern. **Zurück** nimmt den letzten Werkstattschritt zurück. **‹ Möbel** kehrt zum vorherigen Entwurf zurück. **Im Plan platzieren** erzeugt ein zusätzliches Möbel mit eigener Kennung.

**Dialog mit dem ausgewählten Schrank** nutzt den zuletzt übernommenen Stand. „Werkstattkopie öffnen“ oder „Apri copia in falegnameria“ öffnet eine unbemusterte Kopie. „Werkstattkopie mit Korpus Garnica und Sichtkanten 1 mm“ bzw. „Copia in falegnameria con scocca Garnica e bordi a vista 1 mm“ legt Träger und Kanten gemeinsam an. Die Optionen können auch einzeln beauftragt werden. Die Auswahl WISA oder Garnica bezieht sich auf die beiden lokal hinterlegten [Produktreferenzen](Tischlerei.md). Die Nenndicke wird gegen die gewählte Referenz geprüft. Für 22 mm scheidet die hinterlegte WISA-Variante aus. Eine andere Dicke oder ein Ersatzprodukt wird nicht automatisch gewählt.

**Geometrie und Grenzen**

Die Werkstatt verwendet ganze Millimeter. Die [Übernahme](../../src/moebel/werkstatt/bibliothek.rs) erfasst Anfang und Ende jeder Achse auf 0,001 mm und rundet beide Koordinaten auf ganze mm. Die Differenz ergibt das Werkstattmaß. So bleiben gemeinsame Kanten bündig. `Modellvergleich.csv` zeigt je übernommener Platte und Achse die ursprüngliche Position, das Maß, den Werkstattstand und die Abweichungen. Bei einer Kopie eines Teils bleibt dessen Herkunft sichtbar. Entfernte Teile erscheinen nicht mehr, ergänzte freie Platten stehen nur in der Stückliste. Die Daten enthalten keine Raumkoordinaten.

Die Werkstattkopie enthält einzelne Platten in geschlossener Lage. Das Gebäude behält das parametrische Original mit seinen Bewegungsfunktionen. Spätere Änderungen werden nicht zwischen beiden abgeglichen. Der Sockel bleibt als Höhenversatz erhalten. Griffe, Sockelteile, Kleiderstangen und Führungen fehlen als eigene Konstruktion. Deshalb ist die Werkstatttiefe kleiner als das Außenmaß mit Griff. Träger sind zunächst offen, die generische 3D-Oberfläche bleibt bis zur Dekorwahl erhalten. Die Faserrichtung ist für stehende Platten zunächst V und für liegende U. Produktverfügbarkeit, Fugen, Kanten, Verbindungen, Beschläge und Bohrbilder vor der Fertigung prüfen.

### Prüffall Werkstattkopie am 16. Dezember 2026

Die [Tests](../../src/moebel/werkstatt/bibliothek/tests.rs) vergleichen die ursprünglichen Kanten und Maße mit der unabhängigen Werkstattkopie, prüfen die Gruppenzuordnung von sieben Korpusteilen und erhalten eine vorhandene 1,8-mm-Kante. Für jede der 35 Korpusvorlagen wurde die Übernahme mit automatischen und festen Stärken geprüft. Beim Hanghaus wurde die Werkstatt aus dem Modell bei 1440 × 900, 1280 × 720 und 720 × 640 px bedient. Der Rückweg zur Bibliothek wurde zusätzlich bei 1440 × 900 px geprüft.

Der [Astra-Lauf](../../src/begleitung/gespraech/kuechenprobe/spaltenprobe.rs) verwendete synthetischen Text am Dreitürer mit vier Böden und drei Schubladen in der mittleren Spalte. Die parallelen Rollen für Planung und Kontrolle setzten erst die vier Stärken und öffneten dann mit dem italienischen Auftrag eine Werkstattkopie mit Garnica am Korpus und 1 mm Sichtkanten. Die Aufträge benötigten 4,503 und 3,564 s bei insgesamt 4.924 gemeldeten Tokens. Die Kopie veränderte keine Einrichtung im Modell. Die vorherige Stärkenänderung ließ sich danach zurücknehmen. Auswahl, Zeichnung und Wandanfang im OG blieben unverändert.

Für das separate Beispiel mit 40 mm Rücksprung am dritten Boden erzeugt der Test `schrank_werkstattkopie_beispiel` mit `--ignored --nocapture` lokal eine Mappe. Bei T028 ergeben sich aus 536,160 mm Tiefe 536 mm Fertigmaß und nach der individuellen Kante 534,2 mm Rohmaß. Sieben Korpusteile verwenden Garnica, 29 Teile haben noch keinen bestimmten Träger. Die rechnerische Aufteilung belegt sieben Rohplatten. „0 offen“ im Zuschnitt heißt nur, dass alle 36 Teile auf die eingestellten Formate passen. Die Mappe wurde wieder eingelesen und die Prüfsummen kontrolliert. In Edge ließen sich offline alle 36 Zeichnungsblätter mit DXF-Links bei 1440, 1280 und 720 px Breite öffnen. Der Rückweg vom Zuschnitt zu T028 wurde geprüft.

Bei `95d702e` bestanden in Debug und Release je 1.211 Workspace-Tests, davon 1.097 in CAD. Pro Lauf waren 63 Sondertests ausgenommen. Der oben beschriebene Astra-Test und die Erzeugung der Beispielmappe liefen separat. Das [native Windows-Prüffenster](../../src/raum/messfenster/sichtprobe/schrank.rs) zeigte bei 1920 × 1200 px mit CPU-Darstellung die unabhängige Kopie mit 36 Teilen. Am Unterboden stehen 586,800 mm Modelltiefe und 587 mm Werkstattmaß. Die anschließende Rücknahme stellte das Original wieder her. Auch der reguläre Windows-Start über `KIONOV-Schrank-3D.cmd` und die Offline-Roadmap in Edge bei fünf Breiten wurden geprüft. Offen bleiben Mikrofon, GPU, Linux, Grat, unabhängiger Maschinenimport und Werkstattabnahme.

## Plattenstärken und Teileliste

Im [Hanghaus](../../KIONOV-Schrank-3D.cmd) beim gewählten Dreitürer **Platten** oben in den Eigenschaften öffnen. In der [3D-Bibliothek](../../KIONOV-Moebel-3D.cmd) steht derselbe Schalter bei den Schrank- und Regalvorlagen bereit. Aus der Einzelteilansicht führt **Zur Spalte** dorthin. Ein Häkchen legt die entsprechende Stärke für das ganze Möbel fest. Ohne Häkchen bleibt die bisherige automatische Ableitung aktiv. **Platten** erneut wählen, um zur Fachteilung zurückzukehren. Änderungen am aufgestellten Möbel mit **Übernehmen** speichern.

| Gruppe | Modellgrenzen | Geometrie |
|---|---|---|
| Korpus | 8 bis 50 mm | Seiten, Trennwände, Oberboden, Unterboden und Trennung zum Schubladenblock |
| Front | 6 bis 50 mm | Türblätter und Schubladenfronten. Die stärkere Front nimmt innen Platz ein. |
| Rückwand | 3 bis 40 mm | Die hintere Außenkante bleibt stehen. |
| Regalböden | 6 bis 50 mm | Die Dicke verteilt sich auf beide Seiten der Bodenachse. |

Die Zahlen begrenzen die Geometrie im Entwurf. Die Verfügbarkeit konkreter Platten und die Tragfähigkeit müssen separat geprüft werden. Der Korpus bleibt außen gleich groß. Die freie Breite verteilt sich nach Abzug der Seiten, Trennwände und fest eingetragenen Fachbreiten. Der Schubkasten hinter der Front behält automatisch berechnete Stärken.

**Dialog am ausgewählten Schrank**

1. „Plattenstärken Korpus 22 mm und Rückwand 8 mm.“
2. „Spessori pannelli frontali 20 mm e ripiani 25 mm.“
3. „Plattenstärken?“ liest den Stand und die Summe der einseitigen Plattenflächen aus. „Plattenstärken automatisch“ löst alle vier Festlegungen. „Möbel zurück“ nimmt den letzten Schritt zurück.

Die Änderung gilt für das ganze Möbel. Ein auf eine einzelne Spalte eingeschränkter Plattenauftrag ist deshalb ungültig. Eine unvollständige oder abweichende Agentenantwort verändert die Geometrie nicht.

**CSV kopieren** übernimmt den aktuell dargestellten Entwurf in die Zwischenablage. Jede Zeile steht für eine geschlossene Platte in lokaler Einbaulage. Ursprung hinten links unten, X nach rechts, Y zur Front und Z nach oben. Die Dickenachse bestimmt die beiden Flächenachsen U und V. Bei Dicke in X sind es Y und Z, bei Y sind es X und Z, bei Z sind es X und Y. Maße in mm auf zwei Nachkommastellen gerundet, Dezimalkomma und Semikolon als Feldtrenner. Die Positionsnummer folgt der Modellreihenfolge und kann sich bei einer Umteilung ändern.

Der [Prüffall](../../src/moebel/assets/platten.rs) verwendet einen Schrank mit 1.800 mm Breite und 620 mm Tiefe. Mit den vier Stärken oben misst der dritte Boden der zweiten Spalte bei 40 mm Rücksprung 570,67 × 536,16 × 25,00 mm. Die Tabelle enthält Modellmaße der rechteckigen Hüllkörper mit der im Entwurf gewählten Oberfläche. Sockelblock, Griffe, Kleiderstange, Bohrungen, Beschlagluft, Kanten und Bearbeitungszugaben sind ausgenommen. Die Werkstattkopie ergänzt die Weiterbearbeitung in der [Tischlerwerkstatt](Tischlerei.md).

### Prüfung der Platten am 16. Dezember 2026

Die [Katalogprüfung](../../src/moebel/assets/platten.rs) durchlief alle 35 Schrank- und Regalvorlagen mit automatischen und festen Stärken. Der [Dialogtest](../../src/moebel/assets/auftrag/einzeltests.rs) prüfte die Speicherung in `.kplan`, die Rücknahme, unzulässige Maße und abweichende Agentenantworten. Die Bedienprüfung fand anfangs einen abgeschnittenen Schalter **Fest** bei 720 × 640 px. Nach dem Verschieben der Plattenauswahl in die Kopfzeile gelangen die Auswahl des Korpus, das Speichern, der Rückweg zur festen Breite und die Rücknahme bei 1440 × 900, 1280 × 720 und 720 × 640 px.

Der [separate Astra-Test](../../src/begleitung/gespraech/kuechenprobe/spaltenprobe.rs) verwendete die beiden obigen Textaufträge am synthetischen Dreitürer im EG ohne den zusätzlichen Schubladenblock. Bei laufender Zeichnung im OG arbeiteten Planung und Kontrolle pro Schritt parallel. Die Reihenfolge entsprach dem lokalen Ablauf. Die 19 Platten ergaben nach dem ersten Schritt 17,34 m² und nach dem zweiten 17,37 m². Die Aufträge benötigten 4,857 s und 2,867 s bei zusammen 4.440 gemeldeten Tokens. Beide Änderungen und beide Rücknahmen ließen die angefangene Wand im OG unverändert. Kein Mikrofontest.

Für `54300d0` bestanden in Debug und Release jeweils 1.206 Tests im Workspace, davon 1.092 in CAD. Pro Lauf waren 61 Sondertests ausgenommen. Im [Windows-Prüffenster](../../src/raum/messfenster/sichtprobe/schrank.rs) bei 1920 × 1200 px mit CPU-Darstellung enthielt die zweite Spalte zusätzlich vier Regalböden und drei Schubladen. Für diese Variante meldete das Modell 36 Plattenteile und 20,09 m². Nach der Rücknahme von Plattenstärken, Einzelteil und Aufteilung entsprach das Möbel dem Ausgangsstand. Der reguläre Windows-Start über `KIONOV-Schrank-3D.cmd` öffnete lokal ein reagierendes Fenster. Die Offline-Roadmap bestand die Edge-Prüfung bei fünf Breiten. CSV-Inhalt und Schaltfläche wurden geprüft. Das Einfügen in eine externe Anwendung, GPU, Linux, Grat und die Werkstattabnahme bleiben offen.

## Einzelne Schubladen und Regalböden

1. [Dreitürer im Hanghaus öffnen](../../KIONOV-Schrank-3D.cmd). Die zweite Spalte ist gewählt. „In dieser Spalte vier Regalböden und drei Schubladen unten“ eingeben oder den Schubladenblock von Hand anlegen.
2. Auf die mittlere Schubladenfront oder ihren Griff im 3D-Modell klicken. Alternativ in den Eigenschaften oder der Bibliothek unter **Einzelteile** die Nummer wählen. Schubladen und Böden zählen jeweils von unten, auch wenn der Block oberhalb der Böden liegt. Ein Punkt kennzeichnet abweichende Werte. **Zur Spalte** führt aus der 3D-Teilauswahl zurück.
3. Griffform, Griffhöhe, seitliche Lage und Auszugsweg je Schublade ändern. **Wie Spalte** übernimmt wieder das einzelne Feld. **Alles wie Spalte** entfernt die eigenen Werte dieser Schublade. Unveränderte Felder folgen den Vorgaben der Spalte auch später. Änderungen von Hand mit **Übernehmen** speichern oder **Verwerfen** zurücknehmen.
4. Bei einem Regalboden ist der **Rücksprung** der zusätzliche Abstand hinter der üblichen Vorderkante. Die Rückkante bleibt an der Rückwand. Die resultierende Tiefe steht beim Eingabefeld. 0 mm stellt die normale Tiefe wieder her. Die Modellgrenze von 20 mm Resttiefe ist eine geometrische Plausibilitätsprüfung und keine Aussage zur Tragfähigkeit.

| Ziel | Deutsch | Italiano |
|---|---|---|
| Einzelne Schublade | Die zweite Schublade Griff Knopf und Auszugsweg 45 Prozent. | Il secondo cassetto maniglia pomolo e estrazione al 45 %. |
| Sichtbare Front zeigen | Diese Schublade Griff senkrecht. | Questo cassetto maniglia verticale. |
| Seitenlage ändern | Schublade 2 Griffposition 25 Prozent von links. | Cassetto 2 posizione maniglia 25 % da sinistra. |
| Spaltenvorgabe wiederherstellen | Schublade 2 wie Spalte. | Cassetto 2 come la colonna. |
| Boden zurücksetzen | Den dritten Regalboden Rücksprung 4 cm. | Il terzo ripiano arretramento di 4 cm. |
| Offenen Boden zeigen | Dieser Regalboden Rücksprung 20 mm. | Questo ripiano arretramento 20 mm. |

Einzelne Teile brauchen in der 3D-Ansicht einen eindeutigen Flächentreffer. Im Grundriss oder bei einer geschlossenen Tür zuerst die Spalte auswählen und die Nummer nennen. Die offene Vorschau rechts dient der Kontrolle. Ein geänderter Stellplatz oder eine inzwischen geänderte Aufteilung sperrt eine verspätete Antwort. Vor einer Verringerung der Anzahl die Einzelwerte der entfallenden Nummern zurücksetzen. Bei neuer Teilung bleiben Abweichungen an der Nummer von unten. Sie haben keine eigenen, über einen Umbau der Aufteilung hinaus verfolgten Bauteilkennungen.

### Nachweis am Hanghaus

Am 16. Dezember 2026 bestanden für `59ed937` in Debug und Release jeweils 1.201 Tests im Workspace, davon 1.087 in CAD. Pro Lauf waren 60 Sondertests ausgenommen. Zwei davon liefen separat mit den folgenden Ergebnissen.

Im lokalen Audiotest `schrank_einzel_audio` dauerte die Erkennung der synthetischen Aufnahme auf Deutsch 3,101 s und auf Italienisch 2,806 s. Bei „Diese Schublade“ bzw. „Questo cassetto“ zeigte der simulierte Zeiger auf Schublade 2. Nach dem Wechsel zur dritten Schublade galt der Auszugsweg von 50 % weiterhin nur für die zweite. Beide Male ergaben sich 310 mm. Das sind Einzelmessungen ohne Mikrofon. Der folgende Kontotest verwendete getrennt davon Text.

Der [Live-Test](../../src/begleitung/gespraech/kuechenprobe/spaltenprobe.rs) verwendete zwei synthetische Textaufträge über das in CAD gewählte ChatGPT-Konto. Die erste Änderung benötigte 3,770 s und 2.022 Tokens, die zweite 3,520 s und 1.994 Tokens. Astra erhielt die jeweilige Teilanweisung. Planung und Kontrolle arbeiteten pro Auftrag parallel. Das zweite Ergebnis beruhte auf dem ersten Stand. Nach beiden Änderungen und beiden Rücknahmen entsprachen die Möbel der lokalen Referenz. Zeichnung, Auswahl und Wandanfang im OG blieben gleich.

Die [Modelltests](../../src/moebel/assets/auftrag/einzeltests.rs) prüfen eigene Werte an Schublade 2 und Regalboden 3, feste Höhen, erneutes Öffnen von `.kplan`, Blockwechsel, Rücknahme, unzulässige Antworten und Zeigefehler. Beim Dreitürer mit 620 mm Tiefe legen die drei Griffe bei 65, 45 und 65 Prozent jeweils 403, 279 und 403 mm zurück. Ein [Hocker](../../src/moebel/assets/auftrag/bewegungstests.rs) begrenzt nur den unteren Auszug. Der Grundriss berücksichtigt den weiter ausfahrenden oberen Auszug.

Das [Windows-Prüffenster](../../src/raum/messfenster/sichtprobe/schrank.rs) traf die mittlere Front im 3D-Modell bei 1920 × 1200 px mit CPU-Darstellung. Nur diese Front wechselte von waagrechtem Griff und 403 mm auf Knopf und 279 mm Auszugsweg. Nach zwei Rücknahmen entsprach die Einrichtung exakt dem Anfangsstand. Der reguläre Start über `KIONOV-Schrank-3D.cmd` öffnete lokal ein reagierendes Fenster. Der automatische Bedientest bestand bei 1440 × 900, 1280 × 720 und 720 × 640 px. Die Offline-Roadmap bestand die Edge-Prüfung bei fünf Breiten. In diesem Durchgang blieben GPU, Linux, Grat und die Werkstattprüfung offen.

## Stellplatz und Griffe

Öffne [Schrank in 3D](../../KIONOV-Schrank-3D.cmd) für das eingerichtete Hanghaus oder [Möbelbibliothek](../../KIONOV-Moebel-3D.cmd) für die Auswahl der 122 eigenen Vorlagen. Änderungen gelten je Instanz. Die Katalogvorlage bleibt erhalten.

### Im Raum arbeiten

1. Im Hanghaus in die Mitte einer sichtbaren Schrankspalte klicken oder in der 3D-Ansicht ein Bibliotheksmöbel auswählen. Im Grundriss erfolgt der Klick im aktiven Zeichendialog. Für einen Zeigebefehl den Mauszeiger beim Wort „Sessel“ oder „Möbel“ auf dem Ziel halten.
2. Unter **Stellplatz** die Schrittweite in mm oder den Drehwinkel eingeben. Die graue Kontur zeigt die Ausgangslage. Der Pfeil weist nach vorne, die dicke Linie markiert die Vorderkante. Links und rechts gelten mit Blick auf die Möbelfront. Bei einem kombinierten Auftrag kommt die Drehung zuletzt und erfolgt um die neue Mitte.
3. Das Handwerkzeug sammelt alle Änderungen bis **Übernehmen**. **Stellplatz zurücksetzen** belässt die Parameter der Einrichtung. Ein gültiger Dialogauftrag wird direkt angewendet. **Möbel zurück** nimmt den letzten Schritt zurück. Eine neue Position gilt als von Hand gesetzt und wandert bei der automatischen Neueinrichtung nicht mit.

| Absicht | Deutsch | Italiano |
|---|---|---|
| Objekt zeigen | Schiebe diesen Sessel 20 cm nach links. | Sposta questa poltrona di 20 cm a sinistra. |
| Von einem anderen Geschoss aus | Verschiebe den Sessel im EG Wohnen um 20 cm nach links. | Sposta la poltrona al piano terra soggiorno di 20 cm a sinistra. |
| Gewähltes Möbel | Auswahl 100 mm nach vorne. | Selezione 100 mm in avanti. |
| Weiterdrehen | Und noch 90 Grad im Uhrzeigersinn. | E ancora 90 gradi in senso orario. |
| Maße und Mittelpunkt | Dieses Möbel Position? | Questo mobile posizione? |
| Schritt zurück | Möbel zurück. | Annulla modifica mobile. |

Der [Stellplatz](../../src/moebel/assets/auftrag/stellplatz.rs) verarbeitet ganze mm, cm oder m bis 12 m je Achse und Drehungen zwischen 1° und 359° mit Richtung. Die Prüfung umfasst den Zielplatz im selben Raum, Wände, Fenster, Türschwenkbereiche, Treppen, andere Möbel und einzeln geöffnete Fronten. Sie simuliert keinen Transportweg. Das kleine Schema zeigt Raum und Möbelumrisse. Maßgeblich für die Prüfung ist das CAD-Modell. Mehrdeutige Zeigeziele, veraltete Modellstände und von der lokalen Richtungsprüfung abweichende Astra-Antworten führen zu keiner Änderung.

### Griffe je Schrankspalte

In der [Parameteransicht](../../src/moebel/assets/parameter.rs) bei einer Tür oder einem Schubladenblock unter **Griffhöhe** die Form wählen. **Automatisch** verwendet die bisherige Tür- oder Auszugsform. Zur Wahl stehen auch **Waagrecht**, **Senkrecht** und **Knopf**. **Griff versetzen** aktiviert den seitlichen Wert von 5 bis 95 Prozent des für den Griff verfügbaren Weges auf jeder Front. Bei 50 Prozent sitzt er mittig. Die Vorgabe gilt für die Tür und alle Schubladen ohne abweichenden Einzelwert. Die konstruierte Länge passt sich an die Front an.

* „In dieser Spalte Anschlag rechts und Griff waagrecht und Griffposition 23 Prozent von links.“
* „In questa colonna cerniera a destra e maniglia orizzontale e posizione maniglia 23 % da sinistra.“
* „In dieser Spalte Griff automatisch und Griffposition automatisch.“

Die [3D-Teile](../../src/moebel/assets/koerper.rs) gehören zum jeweiligen Drehflügel oder Auszug und fließen in die Freiraumprüfung ein. Alte Projekte ohne diese beiden Felder behalten die bisherige Geometrie. Die Griffe sind Planungsgeometrie. Herstellerartikel, Lochabstände und Bohrbilder für den Tischler sind noch offen.

### Prüffall vom 16. Dezember 2026

Nach der ersten Fensterprüfung rückte **Stellplatz** neben die Anzahl der Böden und Schubladen. Bei 720 × 640 px war **Fest** zuvor teilweise abgeschnitten. Der [Bedientest](../../src/ausgabetest.rs) prüft nun das Umschalten und die feste Breite bei 1440 × 900, 1280 × 720 und 720 × 640 px. Die beiden größeren Fenster prüfen zusätzlich das Verschieben und Verwerfen. Im abschließenden Debug- und Release-Lauf bestanden jeweils 1.195 Tests im Workspace. 58 Sondertests waren jeweils ausgenommen. Der separat gestartete lokale Audiotest `schrank_zeigen_audio` ordnete synthetische deutsche und italienische Schrankaufträge zur richtigen Spalte zu.

Im [Windows-Prüffenster](../../src/raum/messfenster/sichtprobe/schrank.rs) mit 1920 × 1200 px und CPU-Darstellung trafen Klick und Zeiger die zweite Spalte des Dreitürers. Die Fronten erschienen anschließend mit waagrechten Griffen bei 25 Prozent von links. Nach Rücknahme erkannte die 3D-Auswahl den verschobenen Sessel in R 05 an der neuen Position X 6867 / Y 7215 mm. Beide Rücknahmen stellten die ursprüngliche Möbelliste wieder her. Aufruf mit `--gpu-treffer --sprachzeiger --schrank-3d --cpu`. GPU und natürliche Spracheingabe sind in diesem Lauf ungeprüft.

Die Tests `schrank_stellplatz` prüfen alle 122 Vorlagen auf lokale Achsen, den Sessel in R 05 auf eine abgelehnte Drehung über die Raumkante sowie gleiche Ergebnisse bei Hand- und Dialogbearbeitung. Die Griffprüfung umfasst drei Formen bei je zwei seitlichen Extremwerten auf einer Tür und drei Auszügen. Die lokale Auswahl und die gespeicherten Parameter werden erneut eingelesen.

Im [Live-Test](../../src/begleitung/gespraech/kuechenprobe/spaltenprobe.rs) liefen zwei synthetische Textaufträge mit dem in CAD gewählten ChatGPT-Konto. Astra mit Planung und Kontrolle meldete 4,220 s und 3,199 s sowie je 1.684 Tokens für den Versatz des Sessels um 200 mm und die anschließende Drehung um 90°. An Astra gingen nur die Art des Auftrags und die Bewegungsangabe. Adresse, Raum und Koordinaten blieben lokal. Die beiden Zwischenstände und beide Rücknahmen entsprachen dem lokalen Ablauf. Die angefangene Wand im OG blieb unverändert. Der Test `schrank_stellplatz_astra_live` läuft wegen der Kontingentnutzung nur auf ausdrücklichen Aufruf. Er prüft keine Mikrofonaufnahme.

## Schrankaufteilung während des Zeichnens

### Wand ändern und am versetzten Regal weiterarbeiten

Im [Schrankdialog](../../KIONOV-Schrankdialog.cmd) für H1 die vorbereitete Eingabe ersetzen. Für die Aufträge an der Wand zuerst die betreffende Wand im EG als Arbeitsobjekt binden. Die Nummer 9 gilt für das synthetische Testmodell.

1. „Regal im EG Spalte zwei lichte Breite 480 mm und vier Regalböden.“
2. Für Wand 9 „Tragende Innenwand mit 25 cm Ziegel und Tür mittig 90 cm und Wandanschluss prüfen.“
3. „In questa colonna, tre ripiani.“ Die zweite Spalte desselben Regals hat anschließend drei Böden. Das Innenmaß bleibt 480 mm.
4. „Letzter KI-Schritt an Wand 9 zurück.“ Die frühere Position des Regals wird erneut geprüft. Bei freiem Stellplatz bleibt die neue Aufteilung dort erhalten. „Schrank zurück“ nimmt nur den letzten Möbelschritt zurück.

Auch die Gegenrichtung ist möglich. Der Befehl „Schrank zurück“ nach dem Wandversatz ändert die Innenaufteilung am neuen Stellplatz. Wand und Öffnung bleiben stehen.

**Zuordnung und Grenzen.** [Wanddialog](../../src/begleitung/gespraech/ausbau.rs) und [Möbelwerkzeug](../../src/moebel/assets/auftrag/mitfuehren.rs) führen die Position und die Inneneinteilung nur anhand zusammenhängender, bestätigter Vorher-Nachher-Paare fort. Eine Verschiebung in der Vorschau genügt nicht. Die manuelle Vorschau wird mitgenommen und vor Übernahme neu geprüft. Ändert jemand die Außenmaße oder den Stellplatz außerhalb dieser Folge, bleibt die Rücknahme gesperrt. Eine verspätete Agentenantwort mit alter Position wird verworfen. Die gezielte Rücknahme bezieht sich auf die laufende Sitzung. Der normale Projektverlauf bleibt getrennt.

**Prüffall am 16. Dezember 2026.** Beim Wechsel von 120 auf 280 mm Wanddicke ohne Öffnung rückten Sessel, Regal und Kühlschrank je 70 mm. Der [Dialogtest](../../src/begleitung/gespraech/kuechenprobe/wandregal.rs) nahm Regal und Wand in beiden Reihenfolgen zurück. Bei manueller Höhenänderung des Regals um 10 mm wurden beide Rücknahmen abgelehnt. Auswahl, Zeichnung und nächster Zeichenpunkt im OG blieben unverändert.

**Astra-Liveprobe mit Tür.** Der erste Möbelschritt lief lokal. Das in CAD gewählte ChatGPT-Konto verarbeitete den deutschen Wandauftrag und anschließend die lokale Mitschrift der synthetischen italienischen Aufnahme. Die Rollen Planung und Kontrolle liefen je Auftrag parallel. Die Berichte meldeten nach 7,31 und insgesamt 11,91 Sekunden 4.299 und 1.610 Tokens. Der 250-mm-Ziegelkern mit beidseitig 15 mm Putz schloss geometrisch bündig unter der 220-mm-Decke an. Die Öffnung maß 900 × 2.100 mm. Durch den Öffnungsbereich verschoben sich Sessel und Regal um je 850 mm, der Kühlschrank um 70 mm. Anschlüsse sind zu prüfen. Tragfähigkeit, Sturz und Auflager sind nicht bemessen.

**Lokale Spracherkennung.** Die neutrale Lesung des synthetischen Satzes aus Schritt 3 lieferte „biani“. Die zwei Lesungen mit Möbelwortschatz ergaben beide „ripiani“. Die [Prüfung](../../src/moebel/assets/auftrag/sprache.rs) lässt diese Abweichung nur in der italienischen Folge „in questa colonna“ mit übereinstimmender Anzahl von 2 bis 12 zu. Für „vani“, „piani“, abweichende Zahlen, Fragen und Verneinungen entfällt die Abkürzung. Die vollständige Erkennung dauerte im Live-Test vor der Anpassung 17,22 Sekunden zusätzlich zur Agentenlaufzeit. Danach dauerte die lokale Erkennung in zwei separaten Tests 3,41 und 4,49 Sekunden bei identischer Mitschrift. Die Zeitwerte gelten für das verwendete Testaudio. Es wurde kein Mikrofon aufgezeichnet.

**Windows-Prüfung für `f38d0d5`.** Am 16. Dezember bestanden in Debug und Release jeweils 1.189 Tests, davon 1.075 in CAD. Pro Lauf waren 57 Prüfungen ausgenommen. Die Astra-Probe vor der Beschleunigung und die lokalen Sprachproben vor und nach der Anpassung liefen separat. Der [Entwurfstest](../../src/moebel/assets/auftrag/eigenschaften.rs) erhielt die noch ungespeicherte Teilung beim bestätigten Versatz. Die native 3D-Probe startete den neuen Windows-Build im CPU-Modus und prüfte Auswahl, Änderung und Rücknahme am Schrank. Das Prüffenster schloss sich automatisch. Bereits laufende CAD-Sitzungen blieben auf ihren bisherigen Versionen. Die Offline-Roadmap bestand die Edge-Prüfung bei fünf Breiten. In diesem Durchgang keine Prüfung mit realem Mikrofon, auf GPU, unter Linux oder Grat.

### Spalte ansprechen

Den [Schrankdialog](../../KIONOV-Schrankdialog.cmd) starten, für Italienisch optional mit `--italiano`. Der Einstieg bereitet H1, den lokalen Dialog und den ersten Auftrag vor. Das Mikrofon und die externe Verbindung bleiben beim Start aus. Der erste Auftrag wird erst beim Absenden ausgeführt. Die Änderungen benötigen keine zweite Bestätigung.

| Arbeitsschritt | Deutsch | Italiano |
|---|---|---|
| Schrank in R 03 bearbeiten | Schrank im EG Schlafen eins, Spalte zwei mit vier Regalböden und drei Schubladen unten, Blockhöhe 40 % und Anschlag links. | Armadio al piano terra camera uno, colonna due con quattro ripiani e tre cassetti in basso, blocco 40 % e cerniera a sinistra. |
| Anzahl und Anschlag ändern | Und in dieser Spalte eine Schublade mehr und Anschlag rechts. | E in questa colonna un cassetto in più e cerniera a destra. |
| Block nach oben verschieben und zwei Höhen setzen | Und in dieser Spalte oben und Regalboden 1 auf 250 mm und Fuge 1 auf 100 mm. | E in questa colonna in alto e ripiano 1 a 25 cm e fuga 1 a 10 cm. |
| Zustand abfragen | In dieser Spalte Aufteilung? | In questa colonna divisione? |
| Einzelne Achsen und Bezugskanten abfragen | In dieser Spalte Maße? | In questa colonna misure? |
| Letzte Änderung am Schrank zurücknehmen | Schrank zurück. | Annulla modifica mobile. |

### Feste und veränderliche Fachbreiten

Im [3D-Haus](../../KIONOV-Schrank-3D.cmd) rechts eine Spalte auswählen. **Fest** übernimmt die lichte Breite auf ganze Millimeter gerundet. Den Wert ändern und **Übernehmen** wählen. Ohne **Fest** verteilt sich der Rest der Innenbreite nach den bisherigen Anteilen. Das gilt auch beim Bearbeiten der Vorlage in der Bibliothek.

| Aktion | Deutsch | Italiano |
|---|---|---|
| Aktives Fach festlegen | Mach diese Spalte 48 cm breit. | In questa colonna larghezza netta a 480 mm. |
| Kombination | In dieser Spalte lichte Breite 480 mm und drei Schubladen unten. | In questa colonna larghezza netta 48 cm e tre cassetti in basso. |
| Zurück zur anteiligen Breite | In dieser Spalte Breite wieder automatisch. | In questa colonna larghezza automatica. |
| Innenmaß abfragen | In dieser Spalte Maße? | In questa colonna misure? |

Die Breite wird zwischen den Platten gemessen. In R 03 bleiben bei 1.800 mm Außenbreite, zwei Seiten und zwei Trennwänden von je 19 mm insgesamt 1.724 mm. Bei 480 mm Mitte und gleichen Anteilen außen ergibt das **622 · 480 · 622 mm**. Ist die Kopie der Mitte ebenfalls fest, kommt eine 19-mm-Trennwand dazu. Daraus folgen **372,5 · 480 · 480 · 372,5 mm**. Der Schrank bleibt außen unverändert. Sind alle Breiten fest, muss die Summe einschließlich Platten genau aufgehen. Passt eine Teilung nicht oder unterschreitet ein Fach 50 mm, wird der gesamte Schritt abgewiesen. Die Grenze ist eine geometrische Modellprüfung. Für Schubladen und Beschläge müssen die tatsächlichen Einbaumaße separat geprüft werden.

Alte Projektdateien ohne `fixed_mm` behalten die proportionale Aufteilung. Feste Breiten benötigen eine Version, die das neue Feld kennt. Der Dialog versteht ganze Millimeter oder ganze Zentimeter. Bei einer Kopie bleibt das feste Maß erhalten, bis der Auftrag ein anderes Maß oder die automatische Verteilung verlangt.

**Prüfung der festen Breite am 16. Dezember 2026.** Die [Modelltests](../../src/moebel/assets/auftrag/breitentests.rs) prüfen die Innenkanten der 3D-Böden, unterschiedliche Außenbreiten, feste und anteilige Breiten, ungültige Restbreiten, falsche Agentenantworten, Rücknahme und das Wiederöffnen einer `.kplan`-Datei. Ein [Zeigetest](../../src/moebel/assets/auftrag/zeigen.rs) trifft bei einem gedrehten Schrank beide Fächer neben der Mitte. Auf den beiden 19-mm-Trennwänden bleibt die Auswahl leer.

Der [erweiterte Live-Test](../../src/begleitung/gespraech/kuechenprobe/spaltenprobe.rs) ergänzte den Kopierauftrag um „lichte Breite 48 cm“. Planung und Kontrolle über das in CAD gewählte ChatGPT-Konto liefen parallel. Die Kopie erhielt 480 mm lichte Breite, Anschlag links, drei Schubladen unten und 75 % Auszugsweg. Der italienische Folgeauftrag änderte Öffnungswinkel und Bodenanzahl, die Breite blieb fest. Die Ergebnisse entsprachen dem lokalen Ablauf. Beide Schritte ließen sich während der Arbeit im OG rückgängig machen. Laufzeiten 5,51 und 4,86 Sekunden, zusammen 3.306 gemeldete Tokens. Nur synthetischer Text, kein Mikrofon.

**Windows-Prüfung für `a002fc6`.** Am 16. Dezember bestanden in Debug und Release jeweils 1.185 Tests im Workspace, davon 1.071 in CAD. Pro Lauf waren 55 Prüfungen ausgenommen. Der oben beschriebene Astra-Test lief separat. Der [Klicktest](../../src/ausgabetest.rs) stellte **Fest** bei 1440 × 900, 1280 × 720 und 720 × 640 ein und löste es wieder. Beim ersten Durchgang lag der Schalter im kleinsten Fenster außerhalb des sichtbaren Bereichs. Nach Anpassung der Vorschau bestanden alle drei Größen. Die native 3D-Probe zeigte unter Windows bei 1920 × 1200 im CPU-Modus die automatisch geteilte Breite von 574,7 mm, die Auswahl, die geänderten Schubladen und die Rücknahme. Der Einstieg über `KIONOV-Schrank-3D.cmd` öffnete lokal ein reagierendes Fenster. Die Offline-Roadmap bestand die Edge-Prüfung bei fünf Breiten. In diesem Durchgang keine Prüfung auf GPU, unter Linux oder Grat und keine Werkstattfreigabe.

### Schrankspalten verschieben, kopieren und einfügen

Im [3D-Haus](../../KIONOV-Schrank-3D.cmd) ist die mittlere Spalte des Schranks in R 03 ausgewählt. **←** und **→** tauschen die Spalte mit ihrer Nachbarin. **+** kopiert sie nach rechts, **−** entfernt sie. Unter **…** lässt sich links oder rechts eine Kopie oder ein leeres Fach über die gesamte Innenhöhe einsetzen. **Übernehmen** schreibt die manuelle Vorschau ins Modell. **Verwerfen** setzt den Entwurf zurück.

| Aktion | Deutsch | Italiano |
|---|---|---|
| Nach links verschieben | Verschiebe diese Spalte nach links. | Sposta questa colonna a sinistra. |
| Rechts kopieren und anpassen | Dupliziere diese Spalte rechts und Anschlag links und drei Schubladen unten und Auszugsweg 75 Prozent. | Duplica questa colonna a destra e cerniera a sinistra e tre cassetti in basso e estrazione al 75 %. |
| Kopie weiterbearbeiten | In dieser Spalte Öffnungswinkel auf 60 Grad und vier Regalböden. | In questa colonna angolo di apertura a 60 gradi e quattro ripiani. |
| Nebenan neu aufteilen | Füge rechts daneben eine leere Spalte ein und vier Regalböden. | Inserisci una colonna vuota a destra e quattro ripiani. |
| Entfernen | Entferne diese Spalte. | Elimina questa colonna. |

Die Richtung gilt von vorn auf das Möbel gesehen. Der Korpus bleibt außen gleich groß. Die lichte Breite verteilt sich nach den Anteilen aller Spalten neu, einschließlich der zusätzlichen Trennwand. Eine Kopie übernimmt auch individuell gesetzte Bodenachsen, Schubladenfugen, Türanschlag, Öffnungswinkel, Griffhöhe und Auszugsweg. Danach ist sie unabhängig vom Original. Die Vorlage behält ihren Namen. Zwischen einer und zehn Spalten sind möglich, soweit Maße und Freiraum es erlauben.

Der Dialog übernimmt eine gültige Kombination aus Spaltenänderung und Ausstattung in einem Schritt. **Schrank zurück** nimmt genau diesen Schritt zurück. Nach dem Entfernen per Dialog muss das nächste Ziel neu gewählt oder benannt werden. [Modelltests](../../src/moebel/assets/auftrag/spaltentests.rs) prüfen auch mehrdeutige Befehle, falsche Kopierrichtung, nicht bestellte Zusatzänderungen und den gespeicherten Zustand in einer neu geöffneten `.kplan`-Datei. Die gezielte Rücknahme wird in der laufenden Sitzung geprüft.

**Astra-Liveprobe am 16. Dezember 2026.** Der [Test](../../src/begleitung/gespraech/kuechenprobe/spaltenprobe.rs) übergab die zweite und dritte Tabellenzeile auf Deutsch bzw. Italienisch unmittelbar nacheinander als synthetischen Text an den CAD-Dialog. Über das in CAD gewählte ChatGPT-Konto liefen Planung und Kontrolle je Auftrag parallel. Die beiden Aufträge dauerten 5,88 und 3,73 Sekunden mit zusammen 2.982 gemeldeten Tokens. Die Kopie in Spalte 3 erhielt vier Böden, drei Schubladen unten, 60° Türöffnung und 75 % Auszugsweg. Die Freiraumabfrage ergab 465 mm Überstand ohne erkannten Konflikt beim einzelnen Öffnen. Beide Modellstände entsprachen dem lokalen Ablauf. Die Wand, Auswahl und der nächste Zeichenpunkt im OG blieben auch bei beiden Rücknahmen erhalten. Kein Mikrofontest und keine Aussage zum Restkontingent. Der Live-Test ist vom Standardlauf ausgenommen.

**Windows-Prüfung für `eb2e55b`.** Am 16. Dezember bestanden in Debug und Release jeweils 1.180 Tests, davon 1.066 in CAD. Von den 55 je Lauf ausgenommenen Prüfungen bestanden der Astra-Live-Test und der lokale Sprachtest separat. Der lokale Test verwendete synthetisches Audio für die Zuordnung zum gezeigten Schrank und die Anzahl von Regalböden und Schubladen auf Deutsch und Italienisch. Die neuen Spaltenbefehle wurden als Text getestet.

Der [Klicktest](../../src/ausgabetest.rs) wählte bei 1440 × 900 und 1280 × 720 im Menü **…** eine leere Spalte links, übernahm sie und stellte das Ausgangsmodell wieder her. Die native 3D-Probe bei 1920 × 1200 bestätigte unter CPU-Darstellung die Auswahl der zweiten Spalte, vier Böden und drei Schubladen, die Änderung im Bild und die Rücknahme. Der Einstieg über `KIONOV-Schrank-3D.cmd` öffnete lokal ein reagierendes Fenster. Die Offline-Roadmap bestand die Edge-Prüfung bei fünf Breiten. GPU, Linux, Grat und eine reale Werkstattfreigabe bleiben offen.

### Öffnungswinkel und Auszugsweg

Im [3D-Haus](../../KIONOV-Schrank-3D.cmd) die betreffende Spalte auswählen. Rechts **Geöffnet** einschalten und die Vorschau durch Ziehen drehen. Der **Öffnungswinkel** gilt für die Drehtür. Der **Auszugsweg** gilt für die Schubladen dieser Spalte als Anteil der Korpustiefe. In der aktiven Grundrissauswahl des Dialogs erscheinen Schwenkbogen und Auszugsweg. In der Bibliothek lassen sich die Parameter bereits vor dem Einsetzen einstellen. Die Raumprüfung benötigt einen Stellplatz.

| Aktion | Deutsch | Italiano |
|---|---|---|
| Anpassen | In dieser Spalte Öffnungswinkel auf 60 Grad und drei Schubladen unten und Auszugsweg auf 75 %. | In questa colonna angolo di apertura a 60 gradi e tre cassetti in basso e estrazione al 75 %. |
| Prüfen | In dieser Spalte Freiraum? | In questa colonna spazio libero? |
| Weg suchen | In dieser Spalte Auszugsweg maximieren. | In questa colonna massimizza l’estrazione. |
| Winkel suchen | In dieser Spalte Öffnungswinkel maximieren. | In questa colonna massimizza angolo di apertura. |

**Winkel maximieren** und **Auszugsweg maximieren** stehen auch unter den Eigenschaften am Ende der Parameterliste. Die Handbearbeitung ändert die Vorschau. Der Dialog übernimmt den expliziten Maximierungsauftrag lokal mit gezielter Rücknahme. Die Suche prüft ganze Grad bzw. Prozent zwischen 10 und 90 und lässt alle anderen Parameter stehen. Eine reine Freiraumfrage liest das Modell, ohne es zu ändern. Sie nennt den maximalen Überstand der gewählten Spalte vor der geschlossenen Nennfront und meldet das erste gefundene Hindernis für den Schrank oder eine blockierte Nachbarfront. Die Abfrage und die Suche funktionieren ohne Konto.

**Verfahren und Grenzen.** Fronten und Griffe verwenden die Umrisse ihrer bewegten Quader einschließlich der Höhenlage. Der lineare Auszug überstreicht ein Rechteck. Die [Drehprüfung](../../src/moebel/planung/freiraum.rs) verfeinert mögliche Treffer auf dem ganzen Bogen bis zu einem Bewegungszuschlag von höchstens 0,25 mm. Gegen rechteckige Hindernisse gilt zusätzlich 1 mm Abstand. Angrenzende Möbel zählen mit ihrer geschlossenen, gedrehten Hüllbox. Freiräume zwischen Beinen oder ausgesparte Ecken können dadurch konservativ bewertet werden. Raumgrenzen, Wände, Zimmertüren mit Schwenkbereich und Treppenzonen gehen in die Prüfung ein. Der Auszug wird auch bei späterer Platzierung eines anderen Möbels berücksichtigt. Die Prüfung umfasst jeweils eine Bewegung. Gleichzeitige Öffnungen, bewegliche Fensterflügel, individuelle Beschlagkinematik, Nutzungsflächen und Fertigungstoleranzen benötigen eigene Nachweise.

Ältere Dateien ohne Winkel und Auszugsweg laden mit 78° und 65 %. Bei Standardwerten bleiben die Zusatzfelder in der Datei ausgespart. Abweichende Werte benötigen eine Version, die diese Felder kennt.

**Prüffall im synthetischen Schlafzimmer.** Der [Modelltest](../../src/moebel/assets/auftrag/bewegungstests.rs) stellt einen 400 mm hohen Sitz mit seiner Vorderkante 260 mm vor die mittlere Spalte. Bei 620 mm Korpustiefe können die oberen Schubladen mit 80 % ausfahren. Der gleiche Block unten würde den Sitz treffen. Auch das nachträgliche Einsetzen des Sitzes erkennt den Konflikt. Die Suche ermittelt unten 41 % (254,2 mm), 42 % scheitern am Griff. Die Rücknahme stellt nacheinander den kürzeren Weg und die obere Position wieder her. Ein weiterer Test prüft die Änderung über den deutschen und italienischen Dialog, eine abweichende simulierte Modellantwort und das Wiederöffnen der Projektdatei. Der Geometrietest der Schwenkbewegung verwendet ein 2 mm breites Hindernis zwischen beiden Endlagen, zwei Anschläge und drei Drehungen im Raum.

**Windows-Prüfung für `0a43653`.** Am 16. Dezember bestanden in Debug und Release jeweils 1.175 Tests im Workspace, davon 1.061 in CAD. Pro Lauf waren 54 Prüfungen ausgenommen. Im nativen CPU-Fenster bei 1920 × 1200 zeigte die mittlere Spalte nach dem Textauftrag vier Böden, drei Schubladen und bei 78° einen Überstand von 534 mm. Die Probe bestätigte den Zeigebezug, den Bildwechsel und die vollständige Rücknahme. Der Einstieg über `KIONOV-Schrank-3D.cmd` öffnete lokal ein reagierendes Fenster. Die Offline-Roadmap bestand die Edge-Prüfung bei fünf Breiten. In diesem Durchgang keine Live-Anfrage an Astra, kein Mikrofontest und keine Prüfung unter Linux oder Grat. Der GPU-Test bleibt offen.

Die Angabe „Spalte“ zählt von links. Böden und Fugen zählen von unten im jeweiligen Bereich. Ein neuer Schubladenblock belegt ohne Höhenangabe 35 Prozent der verfügbaren Innenhöhe. Der Schrank im anderen Schlafzimmer bleibt unverändert.

### Höhen im 3D-Modell festlegen

In der [Bibliothek](../../KIONOV-Moebel-3D.cmd) am Möbel die Spalte wählen und im Eigenschaftenbereich zu **Bodenachsen** oder **Fugen** scrollen. Jede Achse hat einen eigenen Bezug. Bei **Relativ** wächst der Abstand mit der lichten Höhe. **Unten** und **Oben** halten den eingegebenen Abstand in ganzen Millimetern zur jeweiligen Kante. Gemessen wird zur Mitte des Bodens oder der Fuge. Bezug ist die lichte Höhe des Fachs oder des Schubladenblocks. Beim Wechsel der Bezugsart wird auf ganze Millimeter bzw. ein Zehntelprozent gerundet.

Nach dem ersten Auftrag aus der Tabelle kann man zum Beispiel sagen oder eingeben

> Und in dieser Spalte Regalboden 4 auf 207 mm von oben und Fuge 2 auf 11 cm von oben.

> E in questa colonna ripiano 4 a 207 mm dall’alto e fuga 2 a 11 cm dall’alto.

Die Nummerierung bleibt von unten. Ohne Richtungsangabe setzt der Auftrag einen festen Abstand von unten. Ein Anschlagwechsel lässt die Teilung bestehen. Bei neuer Anzahl bleiben die festen Achsen erhalten. Zusätzliche Achsen verteilen sich in den Zwischenräumen. Wer weniger Achsen als feste Positionen braucht, kann einzelne Positionen auf **Relativ** umstellen. **Gleich verteilen** löst alle festen Maße der jeweiligen Teilung. Der Wechsel zwischen reiner Schubladenfront und Fach sowie das Entfernen eines Blocks ersetzen dessen Teilung. Zu enge oder gekreuzte Positionen verhindern die Übernahme.

Die [Tests am Modell](../../src/moebel/assets/tests.rs) messen die erzeugten 3D-Körper mit drei Schrankhöhen und beiden Blockrichtungen. Sie prüfen den Wechsel der Bezugskante, die Anzahl zwischen festen Achsen und die Speicherung in `.kplan`. Vorhandene Zahlen in älteren Dateien sind weiterhin Tausendstel der lichten Höhe. Feste Positionen sind Objekte mit `mm` oder `top_mm`. Ältere App-Versionen können diese neuen Einträge nicht lesen.

Die [lokale Adressierung](../../src/moebel/assets/auftrag/sprache.rs) unterstützt Schränke, Regale, Kommoden und Sideboards. Ohne Geschossangabe gilt das aktive Geschoss. Bei mehreren passenden Objekten den Raum nennen oder im Grundriss zeigen. Nach einem nicht eindeutigen Möbelziel verwirft der Dialog den bisherigen Spaltenbezug.

### Schränke im selben Raum unterscheiden

1. Im [Schrankdialog](../../KIONOV-Schrankdialog.cmd) das Auswahlwerkzeug verwenden. Im aktiven Grundriss in eine Schrankspalte klicken. Die türkise Markierung zeigt die gewählte Spalte. Den vorbereiteten Beispieltext durch „In dieser Spalte vier Regalböden“ ersetzen und absenden. Für diese Variante braucht es kein Mikrofon. Solange ein Auftrag abgearbeitet wird, kann die Klickauswahl gesperrt sein.
2. Für den Sprachweg das Mikrofon aktivieren, auf die gewünschte Spalte zeigen und „Dieser Schrank, vier Regalböden und drei Schubladen unten“ sagen. Auf Italienisch funktioniert „Questo armadio, quattro ripiani e tre cassetti in basso“. Die Maus beim Wort „Schrank“ bzw. „armadio“ kurz ruhig halten. Eine ausdrückliche Angabe wie „Dieser Schrank, Spalte zwei, vier Regalböden“ wählt die genannte Spalte am gezeigten Möbel.
3. Im OG weiterzeichnen. „Und in dieser Spalte Anschlag links“ ändert den zuvor bearbeiteten Schrank im EG. Zweimal „Schrank zurück“ nimmt beide Möbeländerungen zurück. Zum Prüfen das EG wieder einblenden.

Der Sprachweg berücksichtigt den aktiven und den zweiten Grundriss sowie die große 3D-Ansicht im Dialog. Ein gezeichneter 2D-Schnitt liefert keine Möbelposition. Beim Tippen wird „Dieser Schrank“ ohne Wortzeit abgewiesen. Auf einer Trennwand des Möbels ist eine ausdrückliche Spaltennummer nötig. Spaltenbreiten, Plattenstärken und Drehung stammen aus der Geometrie des Möbels. Bei mehreren Treffern, fehlender Wortzeit oder veraltetem Möbel bleibt das Modell unverändert. CAD speichert die Mausspur während des Mithörens nur im Arbeitsspeicher für maximal 3.600 Stichproben und im laufenden Betrieb höchstens 90 Sekunden. Die Spur und die lokale Möbelkennung sind kein Bestandteil des Astra-Auftrags.

### Eine Spalte direkt in 3D wählen

[Schrank in 3D](../../KIONOV-Schrank-3D.cmd) öffnet das möblierte EG von H1 mit Blick auf den Dreitürer. Die mittlere Spalte ist ausgewählt. Der Start aktiviert weder Mikrofon noch externe Dienste. Optional schaltet `--italiano` die Dialogsprache um. Die Bedienelemente der Bibliothek sind deutsch. Dieser Einstieg verwendet die CPU-Darstellung, mit `--gpu` als letztem Argument lässt sich der Gerätepfad anfordern.

1. Mit dem Auswahlwerkzeug auf die sichtbare Front einer Spalte klicken. Unten im Bild stehen Raum, Möbel und Spalte. Eine leere Stelle hebt den Bezug auf.
2. Unter **Eigenschaften** die Vorschau mit der Maus drehen. **Geöffnet** zeigt die gewählte Tür und die ausgezogenen Schubladen. Über **+**, **−** und die Pfeile lassen sich Spalten duplizieren, entfernen und verschieben. Die Schaltfläche **Übernehmen** setzt die manuelle Vorschau als gemeinsamen Schritt. Vor dem Wechsel zu einem anderen Möbel oder einem Dialogauftrag den Entwurf übernehmen oder verwerfen. Ein Wechsel des Bezugs kann die ungespeicherte Vorschau ersetzen. Die Handbearbeitung funktioniert auch bei gestopptem Dialog.
3. Im Dialog alternativ „In dieser Spalte vier Regalböden und drei Schubladen unten“ eingeben und senden. Der Hinweis im Eingabefeld ist ein Beispiel. Bei eingeschaltetem Mikrofon kann man beim Wort „Schrank“ direkt zeigen und die Formulierung „Dieser Schrank …“ verwenden.
4. „In dieser Spalte Aufteilung?“ zeigt den Aufbau hinter der geschlossenen Front. „Schrank zurück“ nimmt die Änderung zurück. [Handbearbeitung](../../src/moebel/assets/auftrag/eigenschaften.rs) und Dialog teilen Stellplatzprüfung, Änderungsprotokoll und Rücknahme.

Die GPU liefert die Kennung am Bildpunkt. Bei freien Flächen prüft CAD zusätzlich die tatsächliche Dreiecksgeometrie samt Schnittbox. Eine verdeckte Front, eine Überlagerung mit einem zweiten Möbel und ein veralteter Modellstand liefern keinen eindeutigen Spaltenbezug. Die Blickrichtung verändert die Zählung der Spalten am Möbel nicht.

Die lokale Probe `kionov-plan.exe --gpu-treffer --sprachzeiger --schrank-3d --cpu` verwendet ausschließlich das synthetische Haus. Sie sendet einen Zeigerort und einen Auswahlauftrag durch das CAD-Fenster und prüft einen lokalen Textauftrag. Die Bilder und das Messprotokoll liegen unter `target/Sprachzeiger`. Die Probe enthält weder Mikrofonaufnahme noch eine Anfrage an Astra.

Am 16. Dezember unter Windows trafen beide Wege bei 1920 × 1200 Pixeln im CPU-Bild R 03 Schlafen 1, Dreitürer, Spalte 2. Der Auftrag änderte genau ein Möbel von drei Böden ohne Schubladen auf vier Böden mit drei Schubladen unten. Der Bildausschnitt änderte sich. Nach der Rücknahme war die vollständige Möbelliste wieder identisch. Separat geprüft wurde die identische Änderung per Hand und lokalem Textauftrag mit drei Schubladen oben auf 40 Prozent Höhe und linkem Anschlag.

Für den Hardwaretest `--cpu` weglassen. Vulkan meldete beim Anlegen der Fensteroberfläche auf der Radeon 780M `Parent device is lost`. Der alternative DX12-Start konnte in diesem Build keine Oberfläche erzeugen. Die asynchrone GPU-Antwort wurde im Rust-Test nachgebildet. Der echte Gerätetest bleibt offen.

### Windows-Prüfung für `9b98ece`

In Debug und Release bestanden jeweils 1.171 Tests im Workspace, davon 1.057 in CAD. Pro Lauf waren 54 Prüfungen ausgenommen. Der zusätzliche lokale Test `schrank_zeigen_audio` ordnete synthetische deutsche und italienische Aufnahmen im Grundriss der gezeigten Spalte zu und wechselte anschließend den Anschlag. Für die neue 3D-Ansicht erfolgte die Prüfung des Zeigers separat im CAD-Fenster. Keine Live-Aufnahme und kein neuer Astra-Auftrag.

Der [Bedientest](../../src/ausgabetest.rs) schaltete im Hausfenster bei 1440 × 900 den Schubladenblock ein, verwarf die Vorschau, legte den Block erneut an, übernahm ihn und nahm den Schritt zurück. Die CAD-Fensteraufnahme bei 1920 × 1200 zeigte die geschlossene Front im Haus und rechts die geöffnete Vorschau mit vier Böden und drei Schubladen in Spalte zwei. Der Start über `KIONOV-Schrank-3D.cmd` ergab ein reagierendes Fenster von KIONOV.plan 0.9.9. Die Offline-Roadmap bestand die Edge-Prüfung bei fünf Breiten. Linux und Grat wurden hier nicht geprüft.

### Prüfung der Zeigegeste am 16. Dezember

Die [Dialogtests](../../src/begleitung/gespraech/kuechenprobe.rs) teilen die Stellfläche eines Dreitürers im synthetischen H1 in zwei Schränke im selben Schlafzimmer. Bei 1440 × 900 und 1280 × 720 wählt der Test im geteilten CAD-Fenster per Klick die mittlere Spalte. Der Sprachtest ordnet dem ersten Schrank die gemessene Wortzeit zu und setzt den Zeiger 500 ms später auf den zweiten Schrank. Beim Eintreffen der Mitschrift ist im OG bereits eine Wand gezeichnet. Nur das erste Möbel ändert sich. Anschlagwechsel und zwei gezielte Rücknahmen erhalten die Zeichnung, die Auswahl und den Zeichenpunkt. Die [Geometrieprüfungen](../../src/moebel/assets/auftrag/zeigen.rs) decken auch die gedrehte, asymmetrisch geteilte Variante, zwei Ziele innerhalb von 44 ms, unpassende Möbeltypen und konkurrierende Änderungen ab.

Die gesonderte Windows-Probe `cargo test -p kionov-plan --locked --offline schrank_zeigen_audio -- --ignored --nocapture` arbeitet mit synthetischen Stimmen. Zunächst widersprachen sich „quattro“ und „4“ im Zahlenvergleich. Nach der Korrektur waren Wort und Ziffer gleichwertig. Unterschiedliche Mengen, Richtungen und Verneinungen scheitern in der kurzen Gegenprobe. Die letzte lokale Erkennung dauerte 2,95 s auf Deutsch und 2,61 s auf Italienisch. Die Wortzeiten lagen bei 560 und 830 ms. Der Abgleich mit einem vorgegebenen Transkript lief ebenfalls lokal. Für die Zeigegeste gab es keinen neuen externen Sprach- oder Astra-Aufruf. Die reale Mikrofonbedienung ist noch offen.

Bei eingeschaltetem Astra-Dialog bleiben Geschoss, Raum und Möbelkennung lokal. Der Agent erhält den Anweisungsteil nach der Adresse, die Sprache und Parameter der Spalte. Der Anweisungsteil kann selbst frei eingegebene Angaben enthalten. Bei aktivierter Kontrolle müssen beide Antworten dieselbe Änderung liefern. Der lokale Kern prüft die Werte, die Geometrie, die Stellfläche und die ursprüngliche Möbelfassung vor der Übernahme. Ausdrücklich aktivierte Sprachdienste haben eigene Übertragungseinstellungen. Der Monitor zeigt Raum, Möbel, Spalte und die laufenden Rollen. **Spalte … zurück** nimmt die jüngste Möbeländerung des Schrankdialogs unabhängig von Küchen- und Wandaufträgen zurück. Die gezielte Rücknahme gilt innerhalb der Sitzung.

Die automatische Steuerung beherrscht einen begrenzten Wortschatz und einen Auftrag je Spalte. Der vollständige Raumbezug wird vor der Auswertung des Anweisungsteils lokal benötigt. Die Modellantwort ersetzt weder eine Fabrikationsprüfung noch den Nachweis der freien Öffnungsflächen.

### Regression und Einstieg für feste Höhen

Auf Windows bestanden mit `68f77ce` in Debug und Release jeweils 1.162 Tests, davon 1.048 in CAD. Pro Lauf blieben 53 Spezialtests ausgenommen. Die beiden lokalen Sprachproben `schrank_whisper_h1` und `schrank_und_zeigebefehl_in_einer_sitzung` liefen separat erfolgreich. Bei der Verneinung brauchte Whisper unter gleichzeitiger Kompilierung 18,24 Sekunden und erkannte „Schuhladen“. Der Auftrag änderte nichts. Die beiden Live-Proben oben liefen vor der Ergänzung zur Umverteilung und Maßabfrage.

Der native Oberflächentest klickte im 302 Pixel breiten Editor durch alle drei Bezugsarten. Die Galerie wurde bei vier Fenstergrößen geprüft. Der lokale Start über `KIONOV-Moebel-3D.cmd` öffnete ein reagierendes Fenster mit `--moebel --bibliothek-3d --cpu`. Eine Sichtkontrolle dieses Windows-Fensters und Prüfungen auf anderen Betriebssystemen stehen aus. Die Offline-Roadmap bestand die Prüfung in Edge bei fünf Breiten.

### Regression für den Zeigebezug

Der Stand `874446a` bestand unter Windows in Debug und Release jeweils 1.166 Tests, davon 1.052 im CAD. 54 weitere Tests blieben pro Standardlauf ausgenommen. Sechs davon liefen separat mit lokaler synthetischer Sprache erfolgreich. Neben `schrank_zeigen_audio` waren dies `schrank_whisper_h1`, `schrank_und_zeigebefehl_in_einer_sitzung`, `pointer_audio_real_decoder`, `pointer_audio_assembly_de_it` und `fachfolge_werkstatt_sprache`.

Die lange Fachfolge benötigte parallel zum Release-Build für die Erkennung 22,55 s auf Deutsch und 23,00 s auf Italienisch. Die Probe im Hanghaus ergab 250 mm Ziegelkern, tragende Planungsabsicht, 900 mm mittige Türöffnung und einen oben an der Decke bündigen Kern. Sie verlegte die Leitung neben den Sturz und erhöhte die Zahl der Holzauszüge in Küchenmodul 3 von drei auf vier. Tragfähigkeit, Sturzbemessung, Freigabe des Durchbruchs und Auszugsführung sind weiterhin offen.

Der Einstieg über `KIONOV-Schrankdialog.cmd` öffnete lokal ein reagierendes Windows-Fenster mit `--raumentwurf --geteilt --schrankdialog --cpu`. Die Interaktionen wurden im nativen Oberflächentest geprüft. Eine Sichtkontrolle am laufenden Desktop sowie Tests unter Linux und Grat stehen aus. Die Offline-Roadmap bestand die Prüfung in Edge bei fünf Breiten.

### Prüfung des Schrankdialogs am 16. Dezember

Der [Dialogtest](../../src/begleitung/gespraech/kuechenprobe.rs) schaltet nach der Vorbereitung ins OG, zeichnet dort eine Wand und führt die drei Schritte der Tabelle in beiden Sprachen aus. Der Endstand enthält vier Böden, vier Auszüge im oberen Block, einen Boden auf 250 mm und eine Fuge auf 100 mm. Drei Rücknahmen stellen die ursprüngliche Einrichtung wieder her. Die Zeichnung im OG, die Auswahl und der aktive Zeichenpunkt bleiben dabei erhalten. Eine weitere Prüfung behält eine später bearbeitete Küche bei der gezielten Rücknahme am Regal bei.

Die Tests speisen simulierte Antworten für eine und zwei Astra-Rollen in die laufende Warteschlange ein. Bei abweichender Kontrolle, veraltetem Möbel, unzulässigen Zusatzfeldern, mehrdeutiger Adresse und zu enger Teilung bleibt das Möbel unverändert. Die Zuordnung einer freien Formulierung ist nur anhand von Beispielen geprüft.

### Astra im Hanghaus am 16. Dezember

Die getrennt gestarteten Windows-Tests `schrank_live_astra_de` und `schrank_live_astra_it` nutzten das in CAD ausgewählte ChatGPT-Konto und zwei parallele Rollen mit bestätigtem Modell `gpt-6.3-astra`. Ein gezielter neuer Aufruf mit `cargo test -p kionov-plan --locked schrank_live_astra_ -- --ignored --nocapture --test-threads=1` verbraucht Kontingent. Die regulären Tests lassen beide aus.

| Synthetisches H1 im EG, Schlafen 1, Spalte 2 | Deutsch | Italienisch |
|---|---:|---:|
| Erster Satz, lokal mit Whisper erkannt | 4,90 s | 3,04 s |
| Astra für vier Böden und drei Schubladen unten | 5,95 s · 1.002 Tokens | 4,09 s · 1.000 Tokens |
| Astra für Textfolge mit Anschlag links, Boden 1 auf 250 mm und Fuge 1 auf 100 mm von unten | 3,80 s · 1.028 Tokens | 3,89 s · 1.030 Tokens |

Die Tokenwerte summieren beide Rollen laut Antwort. Sie erlauben keine Aussage über das Restkontingent. Bei jedem Schritt stimmten das vollständige Möbelmodell und der Änderungsbericht mit der lokalen Referenz überein. Jeweils genau ein Möbel änderte sich. Zwei gezielte Rücknahmen stellten die Ausgangslage wieder her. Zeichnung, Auswahl und Zeichenpunkt im OG blieben erhalten. Die Live-Probe nutzte synthetische Stimmen und einen Textfolgeauftrag. Der obere Bezug und die geänderte Anzahl zwischen Fixmaßen werden separat lokal geprüft. Eine Mikrofon- oder Werkstattabnahme steht aus.

Mit `cargo test -p kionov-plan --locked --offline schrank_whisper_h1 -- --ignored --nocapture` wurden sechs synthetische Sätze aus lokalen Stimmen in Deutsch und Italienisch über den lokalen Whisper-Dialog verarbeitet. Whisper transkribierte „Spalte“ im Deutschen als „Kalte“ und „Schalte“. Der Adressparser erkennt diese Varianten nur im passenden Möbelkontext bei lokal verständlicher Anweisung. Die ursprüngliche Mitschrift bleibt sichtbar. Im zweiten Durchlauf funktionierten jeweils die neue Aufteilung, der Wechsel des Anschlags und die Rücknahme. Die Erkennung brauchte während der Kompilierung 9,8 bis 17,6 Sekunden pro Satz. Die Probe belegt weder Echtzeitbetrieb noch die Erkennungsqualität am Mikrofon.

Der Stand `66f503b` bestand unter Windows in Debug und Release je 1.157 Tests mit 50 ausgenommenen Prüfungen. Die separat ausgeführte Sprachprobe bestand nach Ende beider CAD-Builds erneut. Die sechs Erkennungszeiten betrugen 19,05 / 10,23 / 9,75 Sekunden auf Deutsch und 14,97 / 13,70 / 11,54 Sekunden auf Italienisch. Die lange Antwortzeit blieb somit auch ohne gleichzeitigen CAD-Build bestehen. Der Einstieg über `KIONOV-Schrankdialog.cmd` startete ein reagierendes Windows-Fenster mit `--raumentwurf --geteilt --schrankdialog --cpu`. Die Interaktionen wurden über die interne Dialogwarteschlange geprüft. Die Anzeige im laufenden Fenster, andere Betriebssysteme und die freie Spracheingabe am Mikrofon sind für diesen Auftrag noch nicht verifiziert.

### Lokale Sprachprobe mit verkürztem Aufnahmefenster

Im [Schrankdialog](../../KIONOV-Schrankdialog.cmd) ist auch „Den ersten Regalboden auf 250 Millimeter“ oder „Il primo ripiano a 25 centimetri“ nach dem ersten Schritt möglich. Die Höhen beziehen sich auf die letzte gebundene Spalte. Die Textprobe prüft die tatsächliche Veränderung von 252 auf 250 mm und die Rücknahme. Die nachfolgenden Zeitmessungen umfassen den ersten Auftrag, den Anschlagwechsel und die Rücknahme.

| Synthetischer Satz in H1 | Vorher | Mit lokaler Gegenprobe |
|---|---:|---:|
| Schrank in Schlafen 1 einteilen | 19,050 s | 3,629 s |
| Anschlag links | 10,231 s | 0,994 s |
| Schrank zurück | 9,746 s | 0,745 s |
| Armadio in camera 1 | 14,969 s | 2,845 s |
| Cerniera a sinistra | 13,699 s | 0,740 s |
| Annulla modifica mobile | 11,542 s | 0,573 s |

Einzelmessungen mit `schrank_whisper_h1` auf dem Windows-Entwicklungsrechner. Gemessen wurde jeweils die lokale Verarbeitung ab Übergabe des fertigen Audioblocks. Die Sprechzeit, das Erkennen der Pause, die Modelländerung und eine mögliche externe Antwort sind darin nicht enthalten. Die erste Messung pro Sprache umfasst die noch ausstehende Vorbereitung der Erkennung. Der gesamte Test einschließlich Einrichtung und Modellprüfung dauerte vorher 80,86 Sekunden, im Vergleichslauf 10,68 Sekunden. Die Werte hängen von Auslastung und Stimme ab.

Beim Start der lokalen Mikrofonverarbeitung wird geprüft, ob das Projekt passende parametrische Möbel enthält. Mit installiertem Whisper Turbo und zusätzlichem Whisper Small prüft CAD kurze Sätze bis zehn Sekunden zunächst lokal. Das Fenster umfasst den gesamten Sprachabschnitt mit Reserve. Eine neutrale und eine fachbezogene Lesung müssen übereinstimmen. Bei einzelnen bekannten Wortabweichungen wie „Schank“ und „Schrank“ ist eine weitere übereinstimmende Fachlesung erforderlich. Keine allgemeine Lautähnlichkeitssuche. Rust prüft Zahlen, Positionen, Richtungen und die unterstützte Satzform. Ohne Bestätigung läuft die reguläre Erkennung mit der vollständigen Aufnahme. Die Gegenprobe ist auf diese Möbelaufträge beschränkt und kann bei anderen kurzen Sätzen in eingerichteten Projekten zusätzliche Zeit kosten. Über die Mikrofon-API versendete Aufnahmen bleiben von dieser Optimierung unberührt.

#### Wechsel zwischen Werkzeugen

Im separaten Test `schrank_und_zeigebefehl_in_einer_sitzung` verarbeitet derselbe lokale Dialog erst eine neue Schrankteilung und dann „Diese Wand mit dieser Wand verbinden“. Die Erkennung lieferte zwei Wortzeiten bei 330 und 1.290 Millisekunden. Bei „Und in dieser Spalte nicht vier Schubladen“ wechselte CAD zur vollständigen Erkennung. Sie benötigte 16,53 Sekunden, verwechselte Schubladen mit Schuhladen, erhielt aber die Verneinung. Der Schrank blieb unverändert. „Schrank zurück“ stellte danach die ursprüngliche Einrichtung wieder her.

Die separaten Audioproben `pointer_audio_real_decoder`, `pointer_audio_assembly_de_it` und `fachfolge_werkstatt_sprache` prüften die tatsächliche Wandverbindung, den Aufbau und die gewerkeübergreifende Bearbeitung am Hanghaus. Bei der langen Folge mit Wand, Leitung und Küche betrug die lokale Erkennungszeit 16,44 Sekunden auf Deutsch und 17,21 Sekunden auf Italienisch. Die kurzen Zeiten der Möbelprobe lassen sich nicht auf diese Aufträge übertragen.

Der Stand `3cd4d5f` bestand unter Windows in Debug und Release jeweils 1.158 Tests, davon 1.044 in CAD, 46 im Aufmaßkern, 18 im Bildkern und 50 im Geometriekern. Von 51 regulär ausgenommenen Tests bestanden die fünf oben genannten lokalen Audioproben separat. Die Offline-Roadmap wurde in Edge bei fünf Breiten geprüft. Der [Direkteinstieg](../../KIONOV-Schrankdialog.cmd) startete ein reagierendes Windows-Fenster. Diese Messungen erfolgten mit synthetischen Stimmen und lokalem Dialog. Das reale Mikrofon, neue Live-Astra-Aufträge, Linux und eine Sichtprüfung des laufenden Fensters waren nicht Teil des Vergleichs.

## 3D-Bibliothek im Hanghaus · 16. Dezember 2026

[Direkt öffnen](../../KIONOV-Moebel-3D.cmd) oder **Möbel und Materialien → 3D-Bibliothek** wählen. Die 122 KIONOV-Vorlagen verwenden [24 parametrische Bauformen](../../src/moebel/assets/katalog.rs). Gruppen sind Wohnen, Sitzen, Tische, Essen, Arbeit, Schlafen, Stauraum, Kommoden und Flur. In der Suche funktionieren unter anderem Kürzel, Namen, Gruppen und die voreingestellte Haupt- oder Korpusoberfläche.

1. Das Sideboard N09 ist vorgewählt. In der Vorschau mit der Maus drehen. **Front** richtet die Ansicht aus. **3D** setzt die Kamera zurück.
2. Spalte 1 wählen und **Geöffnet** aktivieren. Den Anschlag wechseln. Die Höhen der Böden bleiben dabei erhalten. In Spalte 2 die Zahl der Schubladen ändern und die Fugen einzeln verschieben. Spalte 3 auf **Offenes Regal** stellen. Mit **+** die gewählte Spalte kopieren und mit den Pfeilen verschieben. Die Breite ergibt sich aus dem Anteil an der gesamten lichten Breite.
3. Für Regal und Auszüge in derselben Spalte **Schubladenblock** einschalten. **Oben** und **Unten** am Block tauschen die Lage. Die Blockhöhe bezieht sich auf den nach Abzug der Trennplatte verfügbaren Innenraum. Die Bezugsart für einzelne Fugen und Bodenachsen lässt sich [je Position einstellen](#höhen-im-3d-modell-festlegen).
4. Bei S06 die Seite der Liegefläche ändern. A05 bietet die Seite des Containers und die Anzahl seiner Fronten. B12 hat eine veränderbare Leiterseite und Sprossenzahl. Die Bezeichnung einer Vorlage beschreibt ihren Ausgangszustand. Die aktuellen Einstellungen bestimmen die Geometrie.
5. **Im Plan platzieren** wählen und in einem freien Bereich des Raums absetzen. **R** dreht das Möbel. Ein vorhandenes Stück auswählen und mit **3D konfigurieren** bearbeiten. **Übernehmen** prüft die Platzierung. Eigene Varianten bleiben über **Im Projekt verwendet** zugänglich. Das Öffnen in der Vorschau ändert die gespeicherte Stellung im Gebäude nicht.

Je Möbel sind bis zu zehn Spalten möglich. Pro Spalte lassen sich bis zu zwölf Böden und zwölf Schubladen einstellen, soweit der Platz ausreicht. Der Editor begrenzt die Teilung und prüft Mindestabstände geometrisch. Die Prüfung des Öffnungsraums für Schranktüren und Schubladen ist oben beschrieben. Die Schreibtischcontainer bilden die Fronten ab. Die Schrankauszüge enthalten auch Böden und Seiten. In SVG und DXF bleiben die Teilkonturen vereinfacht. Die automatische Einrichtung wählt die Standardvorlage je unterstützter Familie. Bestehende einfache Möbel behalten ihre Geometrie.

Die Bibliothek enthält eigene Planungsmodelle. Herstellerreferenzen und die Werkstattmappe der getrennten Küchenfunktion gelten nur dort. Für die neuen Vorlagen fehlen insbesondere geprüfte Verbindungen, Beschlagdaten, Toleranzen, Bohrpläne und eine Fertigungsfreigabe.

### Lokal prüfen

Mit `cargo test -p kionov-plan --locked --offline moebel::assets::tests` die [Prüfungen](../../src/moebel/assets/tests.rs) ausführen. Für einen statischen Export vorher die Umgebungsvariable `KIONOV_MOEBEL_3D_DIR` auf einen eigenen leeren Ausgabeordner setzen. Der Test schreibt die Katalogvorlagen als OBJ und MTL in Metern mit Z nach oben, eine CSV und ein Vorschaubild. Gleichnamige Dateien werden überschrieben. Veränderliche Parameter bleiben in der CAD-Projektdatei.

### Lokaler Prüflauf am 16. Dezember

Die Geometrieprüfung erfasste zunächst knapp 20 mm Überstand der vorderen Stuhlreihe bei E01. Nach der Korrektur lagen alle 122 geschlossenen Modellvarianten innerhalb ihrer Stellflächen. Die unabhängige Prüfung der OBJ-Dateien bestätigte die räumlichen Grenzen, Indizes und Materialverweise für 131.296 Dreiecke. Das lokale Archiv enthält 122 OBJ- und 122 MTL-Dateien, die Übersicht und die Katalogtabelle.

Die Bedienprobe öffnete die Bibliothek in H1, betätigte **Geöffnet** und **Im Plan platzieren** und prüfte den Wechsel in den Platzierungsmodus bei 1440 × 900, 1280 × 720, 1024 × 620 und 740 × 550 logischen Pixeln. Eine weitere Probe platzierte einen Sessel, drehte und verschob ihn, prüfte die Ablehnung an der Raumkante und nahm das Entfernen zurück. Der Projekttest prüfte eine geänderte Innenaufteilung mit oberem Auszugsblock nach Speichern, Wiederöffnen, Rücknahme und Wiederherstellen. Der vorherige Stand `b33844c` mit dem kombinierten Hanghausauftrag bestand je 1.148 Tests in Debug und Release.

Beim Stand `c39b8b9` bestanden unter Windows in Debug und Release jeweils 1.153 Tests. Davon entfielen 1.039 auf CAD, 46 auf den Aufmaßkern, 18 auf den Bildkern und 50 auf den Geometriekern. Je Lauf blieben 49 Tests ausgenommen. Die Offline-Roadmap bestand die Prüfung in Edge bei fünf Breiten. Der Direktstart über `KIONOV-Moebel-3D.cmd` öffnete lokal ein reagierendes KIONOV.plan-Fenster mit `--moebel --bibliothek-3d --cpu`. Die Interaktionen wurden im egui-Test geprüft. Ein manueller Sichtvergleich am laufenden Windows-Fenster, Linux, eine Übernahme in fremde CAD-Systeme und die Fertigung stehen aus.

## Küche und Einrichtung

**Neu am 16. Dezember** · [Küche und Tischlerei](Tischlerei.md) bietet 37 Vorlagen, Einzelteile, Herstellerreferenzen und die Ausgabe einer Werkstattmappe. [Holzschubkästen im Schnitt öffnen](../../KIONOV-Holzschubkaesten.cmd). Bei neu erzeugten Küchenzeilen erscheint der Modulaufbau direkt im Gebäudemodell. Bei früher gespeicherten einfachen Küchen bleibt die bisherige Geometrie bis zur bewussten Übernahme einer Konstruktion bestehen.

Der [lokale Einstieg](../../KIONOV-Moebel.cmd) baut das synthetische Haus H1 aus Gelände und Raumprogramm auf. Danach richtet er das Erdgeschoss ein. Für den Vergleich mit dem leeren Grundriss einmal **Zurück** wählen. **Automatisch einrichten** stellt die Einrichtung neu zusammen. Das Beispiel öffnet weder ein Konto noch das Mikrofon.

## Im eigenen Grundriss

1. Im aktiven Geschoss geschlossene Räume zeichnen und die Nutzung im Raumbuch eintragen. Mit **Strg+K** nach **Möbel und Materialien** suchen.
2. **Ganzes Geschoss** wählen oder im Grundriss auf eine freie Stelle in einem Raum klicken. Für einen einzelnen Raum ist auch eine abweichende Einrichtung möglich. Die Auswahl ändert den Eintrag im Raumbuch nicht.
3. **Automatisch einrichten** ergänzt die fehlenden Familien. Der Hinweis unten nennt die Zahl der neuen und ausgelassenen Möbel. Mit der Maus darüberfahren, um die ausgelassenen Stücke je Raum zu sehen.
4. Zum manuellen Zeichnen einen Eintrag in der Bibliothek wählen und im Plan absetzen. **R** dreht den Entwurf vor dem Ablegen. **Esc** oder Rechtsklick beendet die Platzierung. Bestehende Möbel lassen sich ziehen. Koordinaten beziehen sich auf die Mitte der Stellfläche. Winkel, Maße und Oberfläche sind rechts veränderbar. **Kopieren** erzeugt ein unabhängiges Exemplar.
5. **Im Projekt verwendet** gruppiert identische Kombinationen aus Familie, Abmessungen, Oberfläche und Werkstattkonstruktion über alle Geschosse. Ein Klick übernimmt die Variante zum erneuten Platzieren. Die Stückzahl zählt eine Tischgruppe als ein Objekt.
6. **Stellplätze prüfen** nach einer Änderung am Grundriss ausführen. Die Vorschau zeigt mögliche Verschiebungen und offene Stellen. **Umstellen** übernimmt die Vorschläge. Zum Prüfen der Höhe **3D** wählen. Die Ansicht zeigt zuerst das aktive Geschoss.
7. Unter **Bauteile** nach Aufbauname, Kennung, Quelle, Materialname oder Schichtrolle suchen. Die Schichtbreiten entsprechen den Dicken im Katalog. Die Materialzeilen zeigen beim Überfahren die hinterlegten Werte und die Quelle. Die vorhandenen Werkzeuge für Wandtypen, Fensterfamilien und Bauteilzuordnungen bleiben erreichbar. Auch der Aufbauwähler im Wandtyp durchsucht die Materialien einer Bibliothek.

## Modell und Arbeitsablauf

Die Aufträge „Richte das Geschoss ein“ und „Arreda il piano“ verwenden nach der Transkription denselben lokalen Rust-Ablauf wie die Schaltfläche. Die Einrichtung selbst braucht keinen Modellaufruf. Ein separat eingeschalteter externer Sprachdienst behält seine eigenen Übertragungseinstellungen. Die gesamte Ergänzung ist ein Schritt im normalen Projektverlauf. Bereits platzierte Stücke bleiben auch beim erneuten Aufruf erhalten.

Der [Katalog](../../src/moebel/katalog.rs) enthält 17 parametrische Familien mit zehn Oberflächen. Die Darstellung verwendet einfache Teilkörper. Die Oberflächen legen die Farbgebung fest. Sie liefern keine physikalischen Materialkennwerte. Die Bauteilsuche liest die ausgewählte KIONOV-Bibliothek oder deren Beispiele.

Die [Platzierung](../../src/moebel/planung.rs) richtet Kandidaten an Innenkanten aus. Sie prüft auch gedrehte Stellflächen, einspringende Ecken, andere Möbel, Wände, Geschosshöhe, Türbereiche und die geraden Geschosstreppen samt Öffnung. Hohe Teilkörper werden gegen die Fensterbrüstung geprüft. Für die automatische Einrichtung kommen je nach Typ freie Zonen vor dem Möbel hinzu. Flure bleiben frei. Bei Drehtüren prüft der Kern den Schwenkbereich anhand von Anschlag und Öffnungsrichtung sowie eine freie Zone am Durchgang. Installationsanschlüsse, Dachschrägen und Sondertreppen erfordern eine eigene Prüfung.

Die Projektdatei hält dauerhafte Kennungen, Geschoss, Lage, Abmessungen, Raumhöhenversatz, Oberfläche und Platzierungsart. Die Zuordnung zum Raum folgt aus der aktuellen Geometrie. IFC4 erhält einzelne IfcFurnishingElement-Objekte mit triangulierter Geometrie und Eigenschaften. SVG und DXF schreiben die Konturen des aktiven Geschosses auf die Ebene MOEBEL. Ein externer IFC-Rückimport, eine PDF-Ausgabe mit Möblierung und eine Freigabe als Ausführungsplanung sind offen.

## Referenzfall H1

| Raum | Ergebnis der lokalen Automatik |
|---|---|
| Schlafen 1 und 2 | Je ein Doppelbett, ein Kleiderschrank und zwei Nachttische |
| Wohnen | Sofa, Couchtisch, Esstisch mit vier Stühlen, Sessel und Regal |
| Küche | Zeile und Kühlschrank |
| Bad | Duschtasse, Waschtisch, WC und Waschmaschine |
| Flur | Bleibt frei |

Im ersten Versuch sperrte die Höhe des Kopfteils die gesamte Bettfläche unter dem Fenster. Die Prüfung berücksichtigt nun jeden Teilkörper einzeln. [Regressionstests](../../src/moebel/tests.rs) verlangen ein Bett in beiden Schlafzimmern und prüfen die Bearbeitung, Modellgrenzen und Ausgaben. Die [3D-Probe](../../src/raum/fenster/tests.rs) vergleicht die Dreiecke mit dem aktiven Geschoss. Die [Gesprächsprobe](../../src/begleitung/gespraech.rs) speist Text in die lokale Auftragswarteschlange ein.

Der Reiter **Bauteile** zeigt die Wandaufbauten im Projekt. Im Hanghaus führt **Ziegel 25** direkt zum Beispieltyp. Die [Bürotypen](../BIM-10/Buerotypen.md) können im selben Editor gespeichert und gezielt auf eine neue Version gebracht werden.

## Erster Prüfstand am 15. Dezember 2026 vor dem Variantenvergleich

Acht gezielte Windows-Tests mit `cargo test -p kionov-plan --locked --offline moebel_` bestanden. Im EG von H1 entstehen 17 Möbelgruppen in fünf Räumen. Die Bedienprobe betätigt die Schaltfläche für die automatische Einrichtung in der echten CAD-Oberfläche bei 1440 × 900, 1280 × 720 und 1024 × 620 logischen Pixeln. Die Mausprobe platziert und dreht einen Sessel, versucht eine Verschiebung über die Raumkante und verschiebt ihn an einen freien Platz. Löschen und Rücknahme erhalten die Objektkennung. Die Gesprächsprobe prüft deutsche und italienische Textaufträge ohne Mikrofon. Die Offline-Roadmap besteht den Edge-Test mit fünf Breiten, Filtern und Direktlink.

Der Quellstand `23d6751` bestand unter Windows in Debug und Release jeweils 1.110 Tests. Davon entfallen 996 auf CAD, 46 auf den Aufmaßkern, 18 auf den Bildkern und 50 auf den Geometriekern. 43 Tests waren je Lauf als ignoriert markiert. Der Start über `KIONOV-Moebel.cmd` mit dem Argument `--moebel` für das CAD-Programm ergab ein reagierendes Windows-Fenster. Die Eingaben wurden separat über simulierte Mausereignisse im nativen UI geprüft. Eine visuelle Kontrolle des geöffneten Windows-Fensters, der reale Sprachdienst, Linux und Fremdprogramme waren nicht Teil dieses Tests.

## Varianten und Laufwege am 15. Dezember 2026

**Varianten** öffnet den Vergleich für den gewählten Raum oder das Geschoss. Die Wegbreite ist im Vergleich einstellbar. Vorherige Stellflächen erscheinen grau, neue Stellflächen und Wege türkis. Rote Ausrufezeichen kennzeichnen offene Ziele. Rechts stehen die betroffenen Möbel und bei Größenänderungen die alten und neuen Maße. **Übernehmen** oder **Mit neuen Maßen übernehmen** schreibt einen gemeinsamen Änderungsschritt. **Zurück zum Plan** verwirft die Vorschau. Die normale Rücknahme stellt auch frühere Maße wieder her.

| Auftrag auf Deutsch | Auftrag auf Italienisch | Wirkung im aktiven Geschoss |
|---|---|---|
| Optimiere die Laufwege. | Ottimizza i percorsi. | Sucht eine Verbesserung bei gleichen Möbelmaßen. |
| Optimiere die Laufwege mit kompakten Möbeln. | Ottimizza i percorsi con mobili compatti. | Erlaubt zusätzlich kleinere Schlafzimmermöbel, wenn dadurch mehr Ziele zugänglich werden. |
| Wegeoptimierung zurücknehmen. | Annulla l’ottimizzazione dei percorsi. | Nimmt den letzten Optimierungsauftrag der Sitzung gezielt zurück. |

Der lokale Auftrag rechnet im Hintergrund mit 60 cm Wegbreite. Änderungen im OG bleiben beim Einrichten des EG erhalten. Die Automatik bewegt nur automatisch platzierte Stücke. Die Prüfung verwirft inzwischen überholte Ergebnisse. Wurde ein verschobenes Stück von Hand geändert oder ist sein alter Platz inzwischen belegt, stoppt die gezielte Rücknahme.

### Messung am eingerichteten EG

Nach der genaueren Prüfung des Türschwenkbereichs passen beide Nachttische in jedes Schlafzimmer. Es entstehen 19 Möbelgruppen in fünf Räumen. Die Suche hat über die Räume verteilt 84 unterschiedliche Anordnungen geprüft. Daraus ergeben sich im H1 vier Alternativen zum Ausgangsstand.

| Anordnung | Geänderte Möbel | Davon mit neuen Maßen | Erreichbare Fläche | Summe der erreichbaren Wege | Offene Ziele |
|---|---:|---:|---:|---:|---:|
| Ausgangsstand | 0 | 0 | 32,82 m² | 75,87 m | 3 |
| Variante 1 | 11 | 0 | 34,54 m² | 67,97 m | 3 |
| Variante 2 | 11 | 0 | 36,12 m² | 77,42 m | 3 |
| Variante 3 | 11 | 0 | 29,83 m² | 70,82 m | 3 |
| Kompakt | 18 | 5 | 38,59 m² | 79,11 m | 0 |

Offen bleiben bei gleichen Maßen der zweite Nachttisch in jedem Schlafzimmer und der Kleiderschrank in Schlafen 1. Bei **Kompakt** kommen diese drei Wege zur Summe hinzu. Die Weglängen sind daher nur bei identischen erreichbaren Zielen direkt vergleichbar. Mit einem manuell fixierten ersten Bett bleibt im kompakten Vorschlag ein Nachttisch unerreichbar.

Die [Wegeprüfung](../../src/moebel/planung/wege.rs) sucht im 5-cm-Raster rechtwinklige Wege von der ersten zugänglichen Tür eines Raums zu weiteren Türzugängen und den angenommenen Bedienseiten der Möbel. Eine Tür zwischen zwei Räumen kann zwei Zugänge liefern. Die erreichbare Fläche beschreibt die verbundenen Rasterzellen für die gewählte Breite. Die Berechnung berücksichtigt Wände, geöffnete Türflügel, Möbel, gerade Treppen und Treppenöffnungen. Sie bewertet weder den gesamten Weg durch das Haus noch Wendevorgänge oder Barrierefreiheit. Die kompakten Maße sind Entwurfsannahmen. Ein real lieferbares Möbel muss gesondert ausgewählt werden.

Alle 14 gezielten Möbeltests bestanden unter Windows. Ein 80 cm breiter Durchgang trennt die Prüffälle für 60 und 90 cm. Die native Bedienprobe klickt auf **Varianten**, **Variante 1**, **Übernehmen** und **Zurück** bei 1440 × 900, 1280 × 720, 1024 × 620 und 720 × 620 logischen Pixeln. Die Gesprächsprobe speist beide Optimierungsaufträge in beiden Sprachen nach der Transkription ein, zeichnet gleichzeitig eine Wand im OG und prüft nach gezielter Rücknahme das unveränderte OG einschließlich Auswahl und Zeichenpunkt. Mikrofon und externer Dienst blieben aus.

### Start des Windows-Beispiels

Der erste Start des neuen Builds brach beim Einrichten des wgpu-Fensters mit `Parent device is lost` und dem Prozesscode 101 ab. Der direkte Aufruf `KIONOV-Moebel.cmd --cpu` öffnete dasselbe Beispiel über Glow. Der Starter versucht nun bei einem vorhandenen Debug-Build und Windows PowerShell einmalig diesen zweiten Weg, wenn das Programm in den ersten acht Sekunden mit Code 101 abbricht. Dieser Code erfasst auch andere frühe Rust-Panics. Nach regulärem Schließen startet das Programm nicht erneut. Der Start über die unveränderte Kommandozeile `KIONOV-Moebel.cmd` ergab im Test ein reagierendes Fenster mit `--moebel --cpu`. Der reguläre GPU-Einstieg bleibt auf diesem System zu prüfen.

### Vollständiger Testlauf

Der Rust-Stand `7d9de23` bestand unter Windows in Debug und Release jeweils 1.116 Tests, davon 1.002 im CAD, 46 im Aufmaßkern, 18 im Bildkern und 50 im Geometriekern. Pro Lauf waren 43 Tests als ignoriert markiert. Die Offline-Roadmap bestand den Edge-Test mit fünf Breiten, Filter und Direktlink. Der gesondert geprüfte Starter steht in `380c5aa`. Die Prüfung des Windows-Fensters erfasste Prozess, Startargumente, Fenstertitel und Reaktion. Eine visuelle Kontrolle am Bildschirm, Linux und eine Prüfung mit realen Möbelmaßen stehen aus.

## 15. Dezember 2026 · Wände bearbeiten und Möbel mitführen

Im [Hanghaus](../../KIONOV-Moebel.cmd) ist **Möbel mitführen** zunächst aktiv. Das Häkchen gilt für die laufende Sitzung. Manuell gesetzte oder verschobene Möbel sind zunächst fixiert. Bei Auswahl eines Möbels lässt sich **Position fixieren** einzeln umschalten. Auch die Wegeoptimierung beachtet diese Einstellung.

- **Wand oder Öffnung bearbeiten** prüft beim Absetzen, ob neue Überschneidungen entstanden sind. Die alte Position erscheint grau, die neue türkis mit dem Versatz in Zentimetern. Das rote Ausrufezeichen markiert offene Stellen. Die Einblendung endet nach acht Sekunden oder beim nächsten Modellstand. In geteilten Grundrissen erscheinen die Markierungen auf dem betroffenen Geschoss.
- **Stellplätze prüfen** zeigt für einen Raum oder das Geschoss eine eigene Vorschau. **Umstellen** übernimmt die gefundenen Ersatzplätze auch bei ausgeschaltetem Mitführen. **Abbrechen** lässt alles stehen. Ein zwischenzeitlich geänderter Plan erfordert eine neue Prüfung.
- **Bauteile → Ziegel 25** zeigt die Wirkung einer neuen Wanddicke vor der Übernahme. Beim direkten Zeichnen und bei der [Typübernahme](../BIM-10/Buerotypen.md) darf der Planer offene Stellen behalten. Der Dialogauftrag stoppt vor der Übernahme, wenn ein neuer Konflikt ungelöst bleibt.
- **Oberfläche** ändert das Material eines ausgewählten Möbels, ohne die Position zu fixieren. Bei anderen Oberflächen innerhalb derselben Familie zeigen **Raum** und **Geschoss** die Zahl der weiteren betroffenen Exemplare. Ein Klick überträgt die Oberfläche in einem Rücknahmeschritt. Abmessungen, Lage und Fixierung bleiben erhalten. Im Hanghaus lassen sich so die Oberflächen von einem weiteren Nachttisch im Zimmer oder drei weiteren Nachttischen im EG ändern.

### Verfahren und Grenzen

Die [Suche](../../src/moebel/planung/nachfuehren.rs) prüft zuerst gemeinsamen Versatz, danach einzelne Möbel in zwei Reihenfolgen. Sie sucht in Möbelachsen, senkrecht zu Raumkanten und entlang von Winkelhalbierenden bis 1,20 m. Sie behält Kennung, Material, Ausrichtung, Maße und Höhe bei. Pro Raum müssen Raumkennung, begrenzende Wände und Fußbodenhöhe zusammenpassen. Die Prüfung berücksichtigt Türschwenkbereiche, Fenster, Treppen und Bedienflächen. Der Vergleich der erforderlichen Zugänge verwendet die oben beschriebene 60-cm-Wegeprüfung. Bereits vorher offene Ziele können offen bleiben.

Die Suche ist begrenzt und kann einen möglichen Platz übersehen. Sie plant weder den Grundriss neu noch ändert sie Anschlüsse. Bei verschobenen Küchenelementen, Kühl- und Sanitärgeräten erscheint ein Prüfhinweis. Bei geänderten Raumgrenzen, zu großen Prüfbereichen und fehlendem Platz ist manuelle Bearbeitung nötig.

### Prüffall H1

Wand 9 wechselt von 120 auf 280 mm. Sessel, Regal und Kühlschrank rücken jeweils um 70 mm in den eigenen Raum. Der Dialogtest spielt den transkribierten Auftrag „Kopiere den Aufbau Ziegel 25.“ im EG ein, während im OG eine Wand entsteht. Er prüft die gemeinsame Rücknahme, den Schutz nachträglicher Änderungen und das unveränderte OG mit Auswahl und Zeichenpunkt. Der Fenstertest schaltet das Mitführen aus und bedient **Stellplätze prüfen**, **Abbrechen**, **Umstellen** und **Zurück** bei 1440 × 900, 1280 × 720, 1024 × 620 und 720 × 620 logischen Pixeln.

### Windows-Prüfung für `ba5b8bc`

In Debug und Release bestanden jeweils 1.125 Tests im Workspace. Davon entfielen 1.011 auf CAD, 46 auf den Aufmaßkern, 18 auf den Bildkern und 50 auf den Geometriekern. Pro Lauf waren 43 Tests als ignoriert markiert. Die Offline-Roadmap bestand die Edge-Prüfung mit fünf Breiten, Filter und Direktlink.

Die direkte Verschiebung von Wand 9 um 80 mm nach links ergab 70 mm Versatz bei Sessel und Regal. Beim zweiten Durchlauf mit fixiertem Möbel blieb dessen Position unverändert. Die Typvorschau ließ die Einrichtung bis zur Übernahme unberührt. Die Rücknahme stellte Wand und Möbel gemeinsam wieder her. Beim Wechsel zu Ziegel 25 im Dialog enthielt die Rückmeldung einen Hinweis auf die zu prüfenden Anschlüsse.

Der Start über `KIONOV-Moebel.cmd` ergab ein reagierendes Fenster von KIONOV.plan 0.9.9 mit `--moebel --cpu`. Der reguläre GPU-Start ist weiterhin offen. Die UI-Tests verwendeten simulierte Eingaben in der nativen Oberfläche. Keine visuelle Abnahme am Bildschirm, kein Linux-Test, kein Mikrofon, kein live angebundener Sprachdienst und keine Prüfung an realen Ausführungsunterlagen.
