# STR-07 · Bemessung der Holzbauteile

> Ergänzung vom 1. Januar 2027 · Für die neuen Rechenwege, Eingaben und verbleibenden Grenzen gilt die [Fachprüfung DE und AT](../STR-18/Fachpruefung-DE-AT.md). Der folgende Bericht dokumentiert den bisherigen Stand.

Stand 25. Dezember 2026 · Paket STR-07, Fach Holz · nur synthetische Daten

**Prüfstand:** Am 25. Dezember 2026 im Release-Bau des gemeinsamen Stands geprüft: Hauptprogramm 1935 Tests bestanden, 70 übersprungen. Bibliothek Tragwerk 412 bestanden, 13 übersprungen. Bewehrung 130 und 9, Holzwerk 18 und 1, Agent 11, Referenzhaus 5. Kein Fehler. Die Oberfläche wurde nicht am Bildschirm geprüft.

## Ergebnis

Der Bemessungslauf sucht für Holzbauteile den kleinsten Kandidaten, der die vorhandenen Nachweise besteht. Kein vorhandenes Rechenverfahren und kein Zahlenwert wurde geändert oder nachgebaut. Neu ist die Auflagerpressung für Brettsperrholz. Ein Vorschlag ist keine Freigabe und ändert weder Modell noch Fachstand.

| Bauteil | Gesucht wird | Nachweise am Kandidaten | Ändert PLAN |
| --- | --- | --- | --- |
| Balken, Sparren, Pfetten, Stützen | Breite und Höhe | Holzbau, dazu Brand, Anschlüsse und Details, soweit eingetragen | ja |
| Balkendecke | gemeinsamer Querschnitt aller Balken | wie oben, dazu Deckennachweis mit Schwingung | ja |
| Brettsperrholz | dünnster Typ der hinterlegten KLH-Reihe | Brettsperrholz | ja |
| Holztafelwand | Beplankung, Verbindungsmittel, Abstand, zuletzt breitere Randrippen | Holztafel | nein |
| Anschluss am Stab | Verbindungsmittel je Reihe, 1 bis 24 | Holzanschluss | nein |
| Verstärkung an Ausklinkung, Durchbruch, Queranschluss | Stäbe je Reihe, 1 bis 12 | Holzdetails | nein |

Zuerst kommt der Querschnitt. Er gilt nur, wenn auch Brand, Anschlüsse und Details am selben Stab eine Lösung haben. Passt er bereits, folgt der Vorschlag für den Anschluss, danach der für die Details. Der Lauf liefert je Bauteil einen Vorschlag, deshalb sind dafür mehrere Durchgänge nötig.

## Schnittgrößen

- Stäbe und Wände rechnen mit den Schnittgrößen des bestätigten Laufs.
- Bei Stäben entfällt für Kandidaten nur der Abgleich mit der FEM-Biegelinie. Sie gehört noch zum alten Querschnitt. Die Durchbiegung selbst wird nachgewiesen.
- Balkendecken und Brettsperrholz brauchen je Kandidat einen **Kontrolllauf** an einer Kopie des Netzes, weil Frequenz, Nachgiebigkeit und Plattenmomente von der Steifigkeit abhängen. Bei Decken sortiert vorher der bestätigte Lauf zu kleine Querschnitte aus. Bei großen Modellen kostet das Rechenzeit. Gemessen ist sie nicht.
- Eigengewicht und Lastumlagerung aus neuen Querschnitten sind erst nach der Neurechnung enthalten. Wird ein Stab mit angesetztem Eigengewicht schwerer, steht das als Hinweis im Vorschlag.

## Zusammenspiel mit dem Bemessungslauf (STR-18)

- Der Lauf rechnet mehrere Durchgänge in einer Kopie und leert dort die Bestätigungen. Die Suche bindet deshalb die Eingaben des Bauteils in einer Arbeitskopie an den aktuellen Lauf. Im Fachstand entsteht dadurch keine Bestätigung. War eine Eingabe für den Lauf nicht bestätigt, steht das als Hinweis im Vorschlag.
- Jede übergebene Eingabe hat eine leere Bestätigung. Nachweis 11 übergibt alle geänderten Anschlüsse des Stabs als Karte mit Namen.
- Breite und Höhe stehen auch unverändert im Vorschlag und belegen den Querschnitt.
- **Offen in STR-18:** Folgt im zweiten Durchgang auf den Querschnitt ein Anschluss, muss der Lauf beide Vorschläge zusammenführen. Der Fall ist dort gemeldet, aber nicht getestet.
- Ein neuer Schichtaufbau aus Brettsperrholz lässt sich laut STR-18 noch nicht ins Modell übernehmen und bleibt dort offen.

## Was sperrt und was nur Hinweis ist

Jeder offene Punkt der Nachweise kommt in `offen` und sperrt die Annahme. Ausgenommen ist eine feste Liste allgemeiner Hinweise je Modul (`HINWEISE` in den Dateien `suche.rs`). Diese stehen als „Hinweis · …“ in `quellen`. Ändert sich ein Wortlaut, sperrt er wieder.

**Entschieden am 25.12.2026:** `ULS_EQU`, also die Lagesicherheit, bleibt ein Hinweis und sperrt nicht. Sie betrifft das Gesamttragwerk und nicht den Querschnitt und ist dort gesondert nachzuweisen.

**Entschieden am 25.12.2026:** Ein fehlender Nachweis des Querdrucks am Auflager sperrt nicht, er warnt nur. Ob er nötig ist, entscheidet die Ingenieurin oder der Ingenieur. Der Nachweis lässt sich jederzeit führen, siehe nächster Abschnitt. Für die Auflagerpressung von Brettsperrholz gilt dasselbe.

Gesperrt wird außerdem bei:

- fehlender Festigkeitsklasse, Nutzungsklasse, Dauer oder Quelle
- eingetragenen Kontakten oder Pressflächen, denen Maße, Beiwerte oder Belege fehlen
- Nachweisen, die der Prüfplan verlangt, für die aber keine Eingaben vorliegen (Anschluss 11, Brand 15, Details 20, Decke 23)
- tragenden Holzbauteilen ohne Eintrag im Fachstand
- `ULS_ACC` ohne Brandnachweis, der alle diese Kombinationen abdeckt
- Festigkeitsklassen ohne Lieferreihe. Es zählen dann nur Querschnitte derselben Klasse im Fachstand

## Querdruck am Auflager

**Stäbe.** Ohne eingetragenen Kontakt laufen alle übrigen Nachweise, auch ohne Lagerungsbeleg. Die Warnung „Kein örtlicher Querdruck ausgewertet“ steht im Ergebnis, am Vorschlag und in der Statik. Eine Aussage zum Querdruck gibt es dann nicht. Ist ein Kontakt eingetragen, gelten seine Pflichtangaben wie bisher, und eine überschrittene Pressung zählt als nicht erfüllt.

- „Querdruck nachweisen“ neben der Warnung öffnet den Abschnitt „Querdruck und Lagerkräfte“.
- „Auflager aus dem Lauf vorschlagen“ legt dort Kontakte an. Aus dem Lauf kommen Station, Druckrichtung und Kraftquelle. Als Kontaktbreite steht die Holzbreite, sie ist die Obergrenze.
- Auflagerlänge, Abstände und Beleg bleiben leer und sind einzutragen. Bis dahin rechnet der Nachweis dieses Stabs nicht. Wer den Kontakt nicht braucht, entfernt ihn.
- Stabenden mit eingetragenem Holzanschluss bekommen keinen Vorschlag.
- Treffen am Knoten weitere Bauteile zusammen, nimmt der Vorschlag den Querkraftsprung statt der Lagerreaktion.

**Brettsperrholz.** Neu ist der Nachweis der Auflagerpressung an Linienlagern. Einzutragen sind je Linie Auflagertiefe, fc,90,k, kc,90 und die Quelle. Hinterlegt ist keiner dieser Werte. „Linienlager aus dem Lauf vorschlagen“ übernimmt Name und Lagerseite.

- Je FEM-Knoten gilt σ = R / (Einflusslänge · Auflagertiefe) ≤ kc,90 · fc,90,k · kmod / γM. R ist die Reaktion der Linie rechtwinklig zur Platte. Maßgebend ist der ungünstigste Knoten.
- Die Pressung gilt als gleichmäßig über die Tiefe. Eine Lastausbreitung wird nicht angesetzt.
- Ist eine Ecke von mehreren Linien fest gehalten, teilt der Lauf ihre Kraft nicht auf. Sie zählt dann für jede Linie ganz. Das liegt auf der sicheren Seite und kann an Ecken hohe Werte ergeben.
- Hebt ein Lager ab, erscheint eine eigene Warnung. Sie sperrt nicht.
- **Offen:** An Einzellagern, Stützen, Unterzügen und Wänden weist der Lauf keine eindeutige Kontaktkraft der Platte aus. Dort bleibt es bei der Warnung, ebenso bei Linien mit Randmoment.
- Ist die Pressung zu hoch, hilft ein dickerer Plattentyp in der Regel nicht. Die Suche findet dann keinen Vorschlag, und das Auflager ist zu ändern.

## Reihen und Quellen

| Reihe | Umfang | Quelle |
| --- | --- | --- |
| KVH NSi, C24/C24M | 23 Vorzugsquerschnitte von 60/100 bis 120/240 | [Überwachungsgemeinschaft KVH, Technische Informationen, 03/2016, Tab. 4.1](https://www.ghz-cham.de/files/downloads/Technische-Informationen-KVH_DUO_Triobalken.pdf), abgeglichen mit [Holzbau Deutschland, 11/2017, Tab. 3](https://www.holzbau-deutschland.de/fileadmin/user_upload/eingebundene_Downloads/2017-11_Information_Ausschreibung_Holzsortimente.pdf) |
| Brettschichtholz | Breite 60 bis 240 mm in 20-mm-Stufen, Höhe 120 bis 2000 mm in 40-mm-Stufen, h/b höchstens 10 | [Studiengemeinschaft Holzleimbau, holzbau handbuch R4 T2 F2, 10/2024, 3.4.4.4](https://informationsdienst-holz.de/fileadmin/Publikationen/2_Holzbau_Handbuch/R04_T02_F02_Herstellung-und-Eigenschaften-von-geklebten-Vollholzprodukten_2024-10.pdf) |
| Brettsperrholz | Typen, die im Modul schon hinterlegt sind | ETA-06/0138, Herstellerseite je Typ im Vorschlag |
| Beplankung und Verbindungsmittel | nur Produkte, die im Fachstand belegt sind | dortige Quelle |

Die Reihen sind nach Fläche geordnet, bei gleicher Fläche zählt die kleinere Höhe. KVH ist in der Regel keilgezinkt. Steht im Nachweis Vollholz ohne Keilzinkung, weist der Vorschlag darauf hin.

## Handrechnungen in den Tests

| Test | Gewählt | Nächstkleinerer | Maßgebend |
| --- | --- | --- | --- |
| Balken, 6 m, G 0,4 und Q 0,6 kN/m | 80/240, η 0,853 | 80/220, η 1,103 | Anfangsdurchbiegung |
| Derselbe Balken auf 30 mm Auflagerlänge, kc,90 = 1 | 120/200, η 0,975 | 80/240, η 1,170 | Querdruck bestimmt die Breite |
| Stütze, 3 m, G 15 und Q 20 kN | 120/120, η 0,686 | 100/100, η 1,366 | Knicken nach 6.23 |
| Balken mit Brand, 30 min dreiseitig | 120/200 | 80/240, Restbreite 18 mm | Kippen im Brandfall |
| Decke, 6 m, G 1,28 und Q 1,8 kN/m je Balken | 80/400, η 0,861, f₁ 8,15 Hz | 100/320, f₁ 6,61 Hz | Kippen, Frequenz über 8 Hz |
| Brettsperrholz, 2,8 × 2,4 m, G 0,7 und Q 2,0 kN/m² | KLH 3s 70 DL, η 0,859 | 3s 60, η 1,350 | Durchbiegung, Navier-Reihe |
| Wand, einseitig beplankt, Wind 6 kN | Abstand 90 mm, η 0,978 | 100 mm, η 1,087 | Verbindungsmittel der Beplankung |
| Anschluss, V 21,6 kN | 2 Bolzen je Reihe | 1 je Reihe | Johansen je Fuge |
| Ausklinkung, V 24,6 kN | 2 Stäbe | 1 Stab | Ausziehen |

Bei der Wand ist der ungünstigere Kandidat der nächstgrößere Abstand. Die Werte der Decke wurden zusätzlich mit einem unabhängigen Skript für Balkenfeld, Punktlast und Impuls nachgerechnet. Beim Brettsperrholz lässt der Test gegenüber der Navier-Reihe 0,08 bis 0,12 in η zu, weil das FEM-Netz grob ist.

Zur Auflagerpressung vergleicht ein Test den Einfeldstreifen von 2,8 m mit dem Gleichgewicht: 3,945 kN/m² ergeben 13,255 kN je Linie von 2,4 m. Bei 3 mm Tiefe, fc,90,k = 2,5 N/mm² und kc,90 = 1 liegt η mindestens bei rund 1,20 und die Platte gilt als nicht erfüllt. Diese Beiwerte sind Prüfannahmen und kein Vorschlag für Projekte.

Weitere Tests prüfen die Warnung ohne Kontakt und ohne Beleg, die vorgeschlagenen Auflager, fehlende Angaben, einen verlangten Brandnachweis ohne Eingaben, das Ende der Reihe bei zu hoher Last, die Materialerkennung und die Reihenfolge der Suche.

## Grenzen

- **Balkenabstand:** wird nicht verändert. Ein anderer Abstand verschiebt Balken in PLAN und braucht ein neues Netz mit neuer Lastverteilung.
- **Wände mit Öffnungen:** bekommen einen Vorschlag, bleiben aber gesperrt. Das Modul verlangt dafür einen gesonderten Nachweis.
- **Breitere Randrippen:** bleiben gesperrt, bis die Endverankerung für die neue Breite belegt ist.
- **Brettsperrholz:** Schwingung und Brand kennt das Modul nicht, Auflagerpressung nur an Linienlagern. Der Vorschlag nennt das als Hinweis und wird dadurch nicht gesperrt. Verlangt ein Projekt diese Nachweise, müssen sie getrennt geführt werden.
- **Einbau:** Raumhöhe, Leitungen, Anschlusshöhen und Lieferlängen prüft die Suche nicht.
- **Anschlussbild:** Teilung, Lage und Durchmesser der Verbindungsmittel bleiben wie eingetragen.
- **Produktbeleg:** Bei neuem KLH-Typ sind Beleg und Bezeichnung im Fachstand nachzuziehen.

## Geänderte Dateien

- `Tragwerk/src/bemessung/holz.rs` und neu `bemessung/holz/stab.rs`, `decke.rs`, `platte.rs`, `tafel.rs`
- neu `suche.rs` in `holzbau`, `holzbrand`, `holzanschluss`, `holzdetails`, `holzdecke`, `brettsperrholz` und `holztafel`. Sie bereiten Kandidaten vor und lesen das Ergebnis des Nachweises
- je Modul eine Zeile `pub(crate) mod suche;`, in den vorhandenen Prüfungen nur die Sichtbarkeit der Beispiele
- `holzbau.rs`: `rechnen` ruft `nachweisen` mit eingeschaltetem Abgleich auf. Das bisherige Ergebnis bleibt gleich

Am 25. Dezember dazugekommen:

- neu `holzbau/auflager.rs` und `brettsperrholz/auflager.rs` mit Vorschlag, Pressungsnachweis und Tests
- `holzbau.rs`, `holzbau/ansicht.rs`, `holzbau/suche.rs` und `holzbau/pruefung.rs`: Beleg nur mit Kontakten verlangt, Warnung mit Weg zur Eingabe
- `brettsperrholz.rs`, `lauf.rs`, `sicht.rs` und `suche.rs`: Pressflächen eingeben, auswerten und anzeigen. Bisherige Stände bleiben gültig
- `holzanschluss.rs`: Station des angeschlossenen Stabendes
- `arbeit.rs`: übergibt der Ansicht Holzbau die eingetragenen Anschlüsse

`bemessung.rs`, die anderen Fächer, `Cargo.toml`, `Cargo.lock`, Roadmap und Lizenzen sind unverändert.
