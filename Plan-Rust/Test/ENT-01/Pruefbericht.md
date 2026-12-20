# ENT-01 · Prüfergebnisse zum ersten Geschossentwurf

## 15. Dezember 2026 · Öffnungen entlang des Messnetzes

Windows-Start mit `--entwurf`. Im unveränderten Beispielauftrag mit Eingang West wurden die Messung H1 und das Ziel „Fenster über Gelände“ gewählt. „Varianten lokal berechnen“ prüfte sechs Kandidaten. Drei Vorschauen erschienen im Flächenvergleich.

| Variante | Eingang | Fenster min. bei 640,000 m | Max. Türdifferenz | Fenster min. bei 639,673 m | Max. Türdifferenz |
|---|---|---:|---:|---:|---:|
| A · Mittelflur | West | 728 mm | 375 mm | 401 mm | 48 mm |
| B · Seitenflur | West | 725 mm | 742 mm | 398 mm | 415 mm |
| C · Seitenflur | Ost | 1.564 mm | 142 mm | 1.237 mm | 469 mm |

Variante C hat den größten Fensterabstand, verfehlt aber den gewünschten Westeingang. „OK EG auf 639.673 m setzen“ änderte die Vorschau aller drei Varianten. Das Projekt wurde nicht überschrieben. Mikrofon und Astra blieben im Windows-Test ungenutzt.

Die Rust-Tests prüfen die Reihenfolge mit einer synthetischen Modellantwort und der analytischen H1-Ebene. Eine separate Bruchlinie zwischen Pfosten und Mitte erreicht 2 m, während alle drei Stichproben unter 1,5 m bleiben. Der Vorschlag zur Höhenanpassung berücksichtigt dieses Maximum. Eine Lücke im Messnetz darf nicht überbrückt werden.

## 14. Dezember 2026 · Variantenauftrag auf Italienisch

Der explizite Live-Test `live_variants` sendete nur den synthetischen Raumwunsch aus der [Anleitung](Entwurf.md) und die Fachanweisung über das erste freigegebene Konto an Astra. Das Antwortmodell wurde geprüft. Die Anfrage meldete 366 Tokens. Der gesamte Test dauerte 5,67 Sekunden. Der Test verwendet den Modellzugriff im Rust-Testprozess. Er prüft keine Kontingentabrechnung und keinen Klick auf den Sendedialog.

Bei 12 × 9 m und OK EG 640,120 m wurden acht Grundrisse lokal geprüft und drei Varianten ausgewählt. Die erste Variante mit Mittelflur und Westeingang erreichte 551 mm maximale Höhendifferenz. Der separate Offline-Test mit fester Antwort fand im Vergleich den Nordeingang mit 24 mm. Nach der Rückkehr zur ersten Variante ergab die manuelle Berechnung des strukturierten Programms dieselbe Geometrie. Die Übernahme ließ sich einschließlich Grundstück rückgängig machen. Weitere Tests behandeln fixierte Konturen und Wandstärken, Fenstermaße, Flurfläche, Sollflächen und ungültige Antworten.

## 14. Dezember 2026 · Eingang im Hanggelände H1

Die Tests in [zugang.rs](../../src/entwurf/dialog/zugang.rs) verwenden 12 × 9 m, OK EG 640,120 m und „Wohnen 24 m², Küche 12 m², Bad 8 m², Schlafzimmer 16 m²“. Beim Nordeingang auf der Außenkante Y = 0,350 m liegt die Türmitte bei X = 6,733 m. Die Kontrollrechnung folgt der synthetischen Ebene Z = 640,100 + 0,01 X − 0,09 Y. Das Gelände liegt an den drei Proben rund 10,58 / 15,83 / 21,08 mm über OK EG. Mit dem vorgeschlagenen Bezug von 640,136 m sinkt die größte absolute Abweichung auf rund 5,42 mm. Das ist eine rechnerische Differenz im Testmodell, keine Aussage über die Genauigkeit einer Vermessung.

Eine Vorgabe „Eingang Süd“ setzte sich gegen die kleinere Höhendifferenz im Norden durch. Nach einer Verschiebung um einen Meter nach Osten und Anhebung um 100 mm stieg die Differenz in jeder Vergleichsvariante um 90 mm. Bei einer Platzierung außerhalb des Grundstücks wurden alle Höhenwerte verworfen. Ohne Lagekontrolle blieben die frühere Reihenfolge und der manuell eingestellte Höhenbezug bestehen.

**Bedienprobe** · Im Rust-Dialog löste ein simulierter Klick auf „OK EG auf 640.136 m setzen“ eine Neuberechnung aller drei Vorschauen aus. Das Ausgangsprojekt blieb leer. Nach Trennung des früheren Screenshot-Aufrufs startete `KIONOV-Entwurf.cmd` ohne die zuvor beobachtete Unterbrechung. Der gesperrte Windows-Desktop verhinderte eine abschließende Sichtprüfung.

## 14. Dezember 2026 · Ausbau des Hanghauses H1

**Einstieg** · Die Hausdatei mit UG, EG und OG in Revision 2 öffnen. Unter **Architektur → 3D → Haus ausbauen** bestimmen die Haken den Umfang der Änderung. Die Reiter wechseln zwischen den Eingaben. Unter **Schichten** können die Werte unmittelbar eingegeben oder aus einem lokalen Auftrag vorgeschlagen werden. Ein Vorschlag lässt sich ablehnen oder in die Eingaben kopieren. Erst **Änderungen prüfen → Ausbau übernehmen** ändert das Modell. Zum Vergleich mit dem ursprünglichen Haus unter einem neuen Namen speichern.

**Referenzgeometrie** · Zwei Läufe mit je 4,50 m horizontaler Lauflänge und 1,00 m Breite. Bei 16 bzw. 18 Steigungen verbleiben am letzten überdeckten Auftritt rechnerisch 2,190 m bzw. 2,104 m. Die Deckenöffnungen messen 4,29 und 3,79 m². Das 1,10 × 2,20 m große Podest markiert die nutzbare Zone auf der EG-Platte. Das zweite Kopfhöhenmaß liegt nur rund 4 mm über dem eingestellten Mindestwert. Der Test umfasst keine Ausführungstoleranzen, Geländer, Kopfhöhen unter Installationen, Türen oder Prüfung der Wohnfläche.

**Gelände** · Die Grube folgt dem achsparallelen Hüllrechteck der Kellerplatte, der halben Wanddicke, dem Arbeitsraum von 0,80 m und einer horizontalen Böschungsbreite von 2,00 m. Ergebnis am eben geneigten H1-Gelände sind 636,77 m Sohlenhöhe, 151,51 m² Sohlenfläche und 609,75 m³ Aushub. Der äußere Ring übernimmt die Geländehöhen an den vier Ecken. Bei unregelmäßigem Bestand kann sich die Triangulation auch außerhalb ändern. Bruchlinien und vorhandene Erdarbeiten sperren die Erzeugung. Nach einer Kelleränderung die Grube separat neu prüfen. Wasser, Böschungssicherung, Bauzustände und Gründung sind damit nicht nachgewiesen.

**Dach** · Die Rust-Probe vergleicht Sattel-, asymmetrisches und Pultdach mit X-parallelem First. Die 2,00 × 2,40 m große Schleppgaube und das 1,10 × 1,50 m große Dachfenster ziehen zusammen 6,45 m² in der Projektion ab. Überlagerungen und gelöschte Referenzen werden abgewiesen. Die Darstellungen sind Flächenmodelle. Die obere Abschlussplatte bleibt erhalten. Die Öffnungen belichten den Dachraum. Für einen bewohnten Dachausbau fehlen unter anderem die Erschließung, vollständig geschnittene Wangen und Laibungen, Abdichtung und konstruktive Nachweise.

**Schichten** · Im Standardfall gehen Außenputz, Dämmung, Kern und Innenputz mit 10/120/155/15 mm in zwölf Wanddetails ein. Bei unveränderten Höhen bleiben 15 mm Belag, 55 mm Estrich und 40 mm Trittschalldämmung. Im 240-mm-Dach liegen rechnerisch 15/180/45 mm. Die [Südwanddetails](../../src/baukoerper/ausbau/anschluss.rs) zeigen Deckenstirn und Traufe als zwei getrennte lokale Schnitte mit eigener Vergrößerung. Die äußere Dämmschicht durchläuft die Stirnseite der Platte. Die Wandsegmente folgen der geneigten Dachunterseite, die Dachschichten sind senkrecht zur Dachfläche bemessen. Der Überstand von der Außenkante des Putzes bis zur Traufe beträgt 450 mm. Die Darstellung gilt für den geraden südlichen Regelquerschnitt abseits der Öffnungen. Die Schichten sind noch keine separat verschnittenen 3D-Körper. Tragfähigkeit, Wärmebrücken, Feuchte und Brandschutz bleiben offen.

**Regression** · Der Test `h1_ausbau_podest_und_grube` prüft die gemeinsame Transaktion, Rücknahme, Wiederholung, veraltete Vorschau, Kodierung und erneutes Einlesen sowie Konflikte mit Wänden, Kopfhöhe, Dachöffnungen, Schichtsumme und bestehender Grube. Der Test `h1_ausbau_agent` prüft zusätzlich mit `KIONOV_AUSBAU_LIVE=1` das lokale Modell. Der erste Lauf lieferte 125 statt 120 mm für „Wanddämmung 12 cm“. Direkt hinter Wanddämmung, Trittschall und Dachdämmung stehende cm- und mm-Werte prüft Rust deshalb separat. Andere Formulierungen müssen weiterhin vollständig kontrolliert werden.

Der zweite lokale Lauf mit Qwen3.5-9B verwechselte Gesamt- und Dämmstärken. Das Modell lieferte 300/40/240 mm, die Maßprüfung ergab 120/40/180 mm. Die 64,53 s Laufzeit der gezielten Tests enthalten Modellstart und parallele Rechnerlast. Das belegt die Korrektur der expliziten Eingabe. Eine fachlich zuverlässige autonome Auswahl freier Maße ist damit nicht belegt. Es wurde kein Plan an einen externen Dienst gesendet.

**Aktueller KI-Test** · Die lokale Anfrage enthält jetzt getrennte Dickenbereiche und den Auftrag. Widersprechen sich erkannte Maßangaben und KI-Antwort, zeigt der Dialog die Rohwerte und die aus den Vorgaben übernommenen Werte. Beim erneuten Live-Test lieferte das Modell direkt 120/40/180 mm. Alle drei gezielten Tests einschließlich des lokalen Auftrags dauerten zusammen 21,83 s. Der erfolgreiche Einzelversuch hebt die fachlichen Grenzen nicht auf.

**Windows und Speicherung** · Den Einstieg über Letzte Datei, Architektur, 3D und Haus ausbauen sowie die Änderungsliste am H1-Original habe ich im Entwicklungsstand vor der abschließenden UI-Überarbeitung geprüft. Die endgültige Variante entstand über den Rust-Dateitest aus der gespeicherten Revision 2. Er prüfte die gemeinsame Rücknahme und Wiederholung und öffnete die Ausbaudatei erneut. Die unabhängige SQLite-Prüfung bestätigte 53 unveränderte Grundrissobjekte, das unveränderte Aufmaß, beide Treppen, die Sohlenhöhe, alle vier Böschungsecken, 609,75 m³ Aushub, zwei Dachöffnungen und zwölf Wanddetails. Der abschließende Start über den KPLAN-Pfad wurde am laufenden Prozess und am nach erfolgreichem Öffnen gespeicherten Projektpfad kontrolliert. Die endgültige Fensterdarstellung war verdeckt. Die visuelle Abnahme der neuen Detailgrafiken, des endgültigen GPU-Bildes und der Skalierung auf weiteren Displays bleibt offen.

**Speicher und Proben** · Beim ersten Workspace-Lauf brach ein bestehender Aufmaßtest mit einem Stacküberlauf ab. Daher liegen Editor, Vorschau und gespeicherter Ausbau jetzt indirekt auf dem Heap. Beim zeitgleichen Bauen und Testen trat außerdem ein Linkerfehler auf. Der anschließende Durchlauf bestand alle 901 Tests des Zwischenstands. Im endgültigen Build bestanden 902 Tests mit vier Testthreads, davon 46 im Aufmaßkern, 18 im Bildkern, 50 im Geometriekern und 788 in KIONOV.plan. Die bedingten Tests für die gespeicherte H1-Datei und die lokale KI wurden zusätzlich mit gesetzter Umgebungsvariable ausgeführt.

Die Dateiprobe lässt sich lokal reproduzieren. In einem separaten Ordner muss die ursprüngliche H1-Datei unter dem Namen `KIONOV-Hanghaus-UG-EG-OG-H1.kplan` liegen. Das Ziel `KIONOV-Hanghaus-Ausbau-H1.kplan` muss frei sein. Die Umgebungsvariable `KIONOV_H1_ORDNER` zeigt auf diesen Ordner. Dann `cargo test --locked --offline -p kionov-plan -- h1_ausbau_dateiprobe --nocapture` ausführen. [Ausbau-Pruefen.py](Ausbau-Pruefen.py) erwartet die beiden Dateien als Argumente, zuerst das Original. Die Prüfung liest beide SQLite-Dateien schreibgeschützt.

Die Offline-Roadmap bestand die Prüfung bei fünf Fensterbreiten mit 246 Paketen und 81 abgeschlossenen Paketen. Die separate LAND-07-Vergleichsrechnung für zwei Bauphasen lief ebenfalls durch. Sie gehört zu einem anderen Referenzfall und erteilt keine Freigabe für H1.

## 14. Dezember 2026 · H1 mit Untergeschoss, Erdgeschoss, Obergeschoss und Dach

Im Windows-Entwicklungsbuild wurde der gespeicherte Skizzenentwurf über **Letzte Datei → Haus aufbauen** erweitert. Die Vorschau zeigte im UG 14, im EG 20 und im OG 19 Objekte. Nach der Übernahme zeigte die GPU-Ansicht drei Geschosse, vier Platten und ein Satteldach. Die neue Datei wurde über **Speichern unter** angelegt. Über die Pfeilschaltflächen ließen sich alle Geschosse gemeinsam zurücknehmen und wiederherstellen. Der Versuch mit Strg+Y in der Einzelgeschoss-3D-Ansicht zeigte keine erkennbare Wirkung. Die Wiederholung über den Pfeil im Grundriss funktionierte.

Nach dem Windows-Neustart der App öffnete sich die Hausdatei in Revision 1 mit den ursprünglichen sechs Raumstempeln im EG. Beide Schnittrichtungen wurden kontrolliert. Revision 2 enthält den Schnitt quer zum First. Die [unabhängige Leseprüfung](H1-Pruefen.py) der zwei KPLAN-Dateien bestätigte die unveränderten 20 EG-Objekte einschließlich der Kennungen und die identischen Grundstücksdaten. Alle 26 Öffnungen sind einer Wand im eigenen Geschoss zugeordnet. Keller −2,880 m, OG +3,130 m, Dachplatte +6,030 m und First +9,272 m stimmen mit dem Schnitt überein.

Für das synthetische Referenzpaar im lokalen Ausgabeordner aus Plan-Rust ausführen.

```powershell
python Test/ENT-01/H1-Pruefen.py ../../output/KIONOV-Hangentwurf-Skizze-H1.kplan ../../output/KIONOV-Hanghaus-UG-EG-OG-H1.kplan
```

Der automatisierte Aufbautest verwendet das Rechteck und die segmentierte Fassade. Er prüft die Übernahme eines manuell geänderten Fensters, die Raum- und Bauteilkennungen, den geschlossenen Giebel, Kodierung und Wiederherstellung sowie die gemeinsame Rücknahme nach einem Geschosswechsel. Bei 25 cm mehr lichter OG-Höhe und 5 cm stärkerer Dachplatte steigt die Traufe um 30 cm. Ein unpassender Plattenumriss, ein Dach über der Grundstücksgrenze und ein doppelter Aufbau wurden abgewiesen.

Der vollständige Lauf mit `cargo test --workspace --locked --offline -- --test-threads=5` bestand unter Windows alle 899 Tests. Darunter waren 785 Tests der Anwendung sowie 46, 18 und 50 in Aufmaß-, Bild- und Geometriekern. Der Offline-Roadmaptest bestand in fünf Fensterbreiten. Offen sind die in der [Anleitung](Mehrgeschossig.md) beschriebenen konstruktiven und fachlichen Prüfungen, die unabhängige Prüfung an einem realen Gebäude und der Linux-Durchlauf. Es wurde kein externes KI-Modell aufgerufen.

## 14. Dezember 2026 · Lagekontrollen und lokaler Raumagent

Der abschließende Durchlauf mit `cargo test --workspace --locked --offline -- --test-threads=5` bestand unter Windows alle 898 Tests. Davon entfielen 784 auf die App, 46 auf den Aufmaßkern, 18 auf den Bildkern und 50 auf den Geometriekern. Der Live-Test mit lokalem Sprachmodell lief separat. Die Offline-Roadmap bestand die Prüfung in fünf Fensterbreiten. Nach dem Test wurden die Zeilenenden der Kontroll-CSV von CRLF auf LF vereinheitlicht.

Der Windows-Dialog zeigt für [H1](H1-Kontrollen.csv) vier Lagepunkte mit maximal 6 mm Differenz an H04 und vier Höhenpunkte mit maximal 8 mm Differenz. Im Test fällt ein Punkt mit je 16 mm Versatz in X und Y bei 20 mm Toleranz durch. Doppelte und unbekannte Kennungen, nicht endliche Zahlen, eine gespiegelte Anordnung und kollineare Kontrollpunkte wurden abgewiesen. Die Lagekontrolle gilt für die angegebenen lokalen Koordinaten. Für alte Dateien ohne Festpunkte erscheint ein Hinweis. Der Prüflauf nach der Lageerweiterung bestand 897 Tests.

Mit `KIONOV_ENTWURF_LIVE=1` durchlief der Rust-Test `entwurf_hanghaus_skizze_raumprogramm_und_kontrolle` den installierten lokalen Modelldienst mit dem Freitext aus der [Anleitung](Entwurf.md). Die erste parallele Kompilierung scheiterte beim Linken. Nach dem Ende der vorherigen Tests ließ sich die neue Testdatei bauen. Der separate Prüflauf dauerte 34,96 s einschließlich Modellstart, Inferenz, synthetischem Rasterumriss, CAD-Prüfung, Modellkodierung, Rücknahme und Wiederherstellung. Es wurde ausschließlich der Beispieltext mit Formatregeln an den lokalen Dienst gesendet.

Ergebnis der lokalen KI war „Wohnen 30 m² Süd, Küche 13 m² neben Wohnen, Schlafen 14 m², Schlafen 14 m², Bad 7 m², Eingang West“. Die Werte sind Wünsche für den Variantenvergleich. Abweichungen der erreichten Raumflächen sind im Grundriss zu prüfen.

Beim zweiten Durchlauf über die Windows-Oberfläche wurde die [leicht gewellte Testkontur](H1-Skizze.png) importiert, auf 12 m Achsbreite skaliert und fixiert. Der lokale Agent lieferte dasselbe Raumprogramm. Nach **Auftrag ersetzen** zeigt der Arbeitsbereich bis zur Neuberechnung kurz wieder den Einstiegstext. Die fixierte Kontur bleibt erhalten. **Räume lokal einteilen** erzeugte drei Varianten. Bei Variante A waren im Vergleich rund 31,6 m² Wohnen, 13,2 m² Küche, 14,3 und 14,6 m² Schlafen, 6,8 m² Bad und 17,3 m² Flur sichtbar. Es gab keine Vergleichshinweise. Die Räume weichen dennoch von den Sollflächen ab.

Die Variante mit Mittelflur und Westeingang wurde in die GPU-Ansicht übernommen und als separate KPLAN-Datei in Revision 1 gespeichert. Eine unabhängige Leseprüfung der beiden lokalen SQLite-Dateien ergab 20 Objekte im Skizzenentwurf und 26 in der Fassadenvariante. Beide Datenbanken bestanden die Integritätsprüfung. Die gespeicherten Grundstücksdaten beider Modelle stimmen vollständig überein, einschließlich 25 Punkten und dem Bezugsniveau 640 m. Die Kontrollpunkte sind Importprüfungen und werden separat geführt.

Offen bleiben reale Freihandskizzen, nicht rechtwinklige Konturen in der lokalen Bilderkennung, unabhängige Vermessungen mit amtlichem Lage- und Höhenbezug, zusätzliche Formulierungen und der Live-Vergleich mit autorisiertem Astra-Zugang.

## 14. Dezember 2026 · Bogenfassade und Diktat am Hanghaus H1

Unter Windows entstand aus dem lokalen Raumprogramm über **Bogenfassade als Variante → Neue Variante prüfen** die Variante D. Wand 1 erhielt bei 12 m Spannweite und 0,80 m Stich einen Zielradius von 22,90 m. Wegen der Fenster blieben sieben von maximal zehn geraden Wandstücken. Die größte Abweichung der Achse vom Kreis betrug 32,9 mm. Die beiden Schlafräume überschritten ihre Zielflächen um rund 2,4 und 3,9 m². Bei OK EG 640 m lag die Differenz zwischen Fußboden und Bestand an den zehn Eckpunkten zwischen −190 und +765 mm.

Nach **Ins Modell übernehmen** waren 15 Wände, sechs Türen und fünf Fenster in der GPU-Ansicht verfügbar. Über **Datei → Öffnen** wurde die lokal gespeicherte KPLAN-Datei in Revision 1 mit 26 Objekten und sechs Räumen erneut geladen. SQLite meldete bei `PRAGMA integrity_check` das Ergebnis `ok`.

An Wand 04 wurde die Höhe von 2,80 auf 3,10 m und Start Y von rund −0,269 auf −0,55 m geändert. Mit **Wandanschlüsse mitziehen** folgten Nachbarwand und Trennwand. Schlafen 1 änderte sich von 16,42 auf 16,56 m² und Schlafen 2 von 17,90 auf 18,05 m². Einmal **Rückgängig** stellte die alte Kontur und beide Ausgangsflächen wieder her. Die Teständerung wurde nicht gespeichert.

Der lokale Whisper-Test erkannte die vorbereitete Teststimme. Die Textfreigabe wurde separat mit synthetischem Diktat geprüft. Es gab keine Mikrofonaufnahme und keine Anfrage an Astra. Das Beispiel prüft weder eine durchgehend gekrümmte Wand noch geneigte Wandflächen oder den konstruktiven Dachanschluss.

Vor der Erweiterung der Lagekontrolle bestanden 896 Rust-Tests im Windows-Entwicklungsprofil, davon 782 in der Anwendung.

## 14. Dezember 2026 · Entwurf auf dem Hanggrundstück

Im Windows-Entwicklungsbuild wurden **Gebäude entwerfen → Hanggrundstück · Vermessung → Hanghaus · Messung laden → Lokal entwerfen** und anschließend **Ins Modell übernehmen** geprüft. Die vier Kontrollen wichen maximal 8 mm ab. Das lokale Raumprogramm lieferte drei Varianten. Variante A mit 12 × 9 m Achsmaßen öffnete sich mit 20 Objekten in der 3D-Ansicht. Das Gelände ist der unveränderte Messstand. Ein Planum und konstruktive Anschlüsse an das Gelände sind separat zu bearbeiten.

Der gezielte Durchlauf mit `cargo test --locked --offline -p kionov-plan -- entwurf hanghaus --test-threads=3` bestand alle 51 Tests. Die synthetische Bildprobe durchläuft Umrisserkennung, fixierte Hülle, Raumprogramm, Wandstärken 42 und 17,5 cm, Übernahme, Modellkodierung, Wiederherstellung und Rücknahme. Ein um einen Meter verfälschter Höhenwert und eine zu grenznahe Außenwand wurden abgewiesen. Die erste Testfassung verglich zwei Gleitkommazahlen exakt. Die Prüfung der Lage verwendet jetzt 10⁻¹⁰ m numerische Toleranz.

Offen bleiben insbesondere Live-Auftrag an Astra, Diktat, freie Wandsysteme und unabhängige Messdaten. Es wurden keine Nutzeraufnahmen übertragen.

## 14. Dezember 2026 · Varianten und Raumprogramm

Unter Windows bestanden alle 861 Tests mit `cargo test --workspace --locked --offline -- --test-threads=3` im Entwicklungsprofil. Davon entfallen 747 auf die Anwendung, 46 auf das Aufmaß, 50 auf die Geometrie und 18 auf den Bildkern. Ein optimierter Release-Lauf, eine Tageslichtberechnung, Linux und ein echter Astra-Auftrag wurden für diesen Stand nicht geprüft.

Die lokale Windows-Version wurde ab **Projekt starten → Gebäude entwerfen → Lokal entwerfen** mit dem [Beispiel](Entwurf.md) bedient. Der Flächenvergleich zeigte drei Varianten bei identischer Hülle. Die Auswahl von A nach B und zurück ließ das Projekt unverändert.

| Geprüfter Wert | A · Mittelflur West | B · Seitenflur West | C · Mittelflur Nord |
|---|---:|---:|---:|
| Wohnen, gewünscht 30 m² | 31,6 | 24,4 | 33,5 |
| Küche, gewünscht 13 m² | 13,2 | 14,2 | 13,9 |
| Innenfläche mit Flur in m² | 97,8 | 96,9 | 98,0 |
| Hinweise im Vergleich | 0 | 3 | 4 |

B zeigte das fehlende Südfenster im Wohnraum sowie Abweichungen von −5,6 m² beim Wohnen und +6,6 m² im Bad. A erfüllt die erkannten Bedingungen innerhalb der 10-Prozent-Toleranz. Daraus folgt keine fachliche Freigabe.

- [Varianten](../../src/entwurf/varianten.rs) prüft unter anderem die vier Eingangsseiten bei acht Räumen, eine fehlende Tür, die gemeinsame Wand, Fensterseiten, Dezimalwerte und widersprüchliche Vorgaben.
- [Dialog](../../src/entwurf/dialog.rs) korrigiert in B die Höhe und entfernt eine Tür. Die Prüfung meldet den fehlenden Türweg, A bleibt unverändert und die Korrektur bleibt bei erneuter Auswahl von B bestehen.
- [Bedienung](../../src/entwurf/bedienprobe.rs) prüft über die Befehlssuche bei 1440 × 900, 1280 × 720 und 720 × 640 den Flächenvergleich, den Variantenwechsel, die Übernahme mit 30 m² Sollfläche im Raumbuch und die Rücknahme.

## Vorheriger Stand · Erster Geschossentwurf

Der Windows-Build wurde lokal mit `cargo test --workspace --locked --offline` im Entwicklungsprofil geprüft. Alle 857 Tests bestanden, davon 743 Anwendungstests, 46 Aufmaß-, 50 Geometrie- und 18 Bildkerntests. Der erste Lauf war an einer zu großen Textur im Testfenster gescheitert. Beide Wortmarken berücksichtigen nun beim Laden die verfügbare Texturgröße.

| Prüfung | Ergebnis |
|---|---|
| [Bedienung](../../src/entwurf/bedienprobe.rs) | Bei 1440 × 900, 1280 × 720 und 720 × 640 über die Befehlssuche geöffnet, lokal entworfen, übernommen und zurückgenommen. |
| [Raumbuch, Grundstück und Dateiformat](../../src/entwurf/tests.rs) | Sechs Raumeinträge samt Flur und sechs Türen geprüft. Grundstück und Raumdaten über den Projekt-Encoder und Decoder verglichen. Gemeinsame Rücknahme, Wiederholung und veraltete Vorschläge geprüft. |
| [Papierplan](../../src/entwurf/tests.rs) | Synthetisches Rasterbild mit vier Außenachsen und einer Innenwand. Bei 12,40 m kalibrierter Breite lag die rekonstruierte Tiefe weniger als 2 cm vom Kontrollwert 9,90 m entfernt. Zwei Räume erkannt. |
| Grundstück | Synthetisches lokales Polygon und OSM-Beispiel geprüft. Falsche Einheiten, Innenringe, zu geringer Grenzabstand und ein konkaver Einschnitt werden abgelehnt. |
| [Astra-Vorschlag](../../src/entwurf/dialog.rs) | Eine synthetische Antwort wurde gegen die unveränderliche Außenkontur, das Kontrollmaß und den vorherigen Entwurf geprüft. Fehlerhafte Antworten ändern das Projekt nicht. |
| [Kontofreigabe](../../src/konto/tests.rs) | Der Test verwendet eine simulierte Kontositzung. Geänderter Text, abweichendes Bild und deaktivierter Kontozugang verhindern eine erneute Nutzung der alten Freigabe. |

## Sichtprüfung im Windows-Fenster

Im ersten Durchlauf über **Projekt starten → Gebäude entwerfen → Lokal entwerfen** entstanden neun Wände, sechs Türen, fünf Fenster, eine Bodenplatte und sechs Raumeinträge. Nach der Übernahme waren die Bauteile im Grundriss und in der GPU-Ansicht sichtbar. Eine Rücknahme setzte den Grundriss auf null Objekte zurück. Die erste gleichmäßige Aufteilung gab dem Bad mehr Fläche als dem Wohnzimmer. Der Folgestand verteilt die Fläche je nach Nutzung und lässt die Innentüren in die Räume statt in den Flur aufschlagen. Bei der erneuten Sichtprüfung des Hauses mit 12 × 9 m Achsmaßen zeigte die Vorschau 30,2 m² für Wohnen, 13,6 m² für die Küche, 14,7 und 15,0 m² für die Schlafzimmer, 7,0 m² für das Bad und 17,3 m² für den Flur. Die Außenecken der Vorschau sind durchgehend gezeichnet.

Die Tests belegen keine allgemeine Messgenauigkeit. Offen bleiben die Antwortqualität eines echten Astra-Kontos, reale Handskizzen, schräge Aufnahmen, mehrere Geschosse, Bilder aus Video, fremde Katasterdaten, Linux und die fachliche Abnahme.

[Anleitung und Referenzgrundstück](Entwurf.md)
