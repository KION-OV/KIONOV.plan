# Fachprüfung der Bemessung in PLAN · Deutschland und Österreich

Stand 1. Januar 2027 · In Prüfung · Erste Eurocode-Generation

## Aussage des Ergebnisses

Ein Vorschlag gehört zu einem Bauteil, dem Gebäudelauf, dem Fachstand und dem Nachweisplan. Erst die bewusste Annahme setzt die vorgesehenen Daten. PLAN erhält Maßänderungen als Auftrag. Die Bestätigung für den neuen Lauf und die fachliche Freigabe bleiben bei der verantwortlichen Person. Eine Vergleichsrechnung oder ein Herstellerbeleg ist keine unabhängige Prüfung.

Die nationalen Grundlagen unten beschreiben den eingeschränkten Rechenweg im Programm. Die am Standort eingeführte Fassung, Übergangsregeln, Änderungen, Zulässigkeit des Verfahrens und die Belege sind am Projekt zu prüfen. Katalogseiten der Normungsinstitute belegen Ausgaben und Anwendungsbereiche. Aus nicht zugänglichen Abschnitten wurden keine Parameter übernommen.

## STR-07 und STR-15 · Stahlbeton

- **Flächen**. Die Fachakte 34 erhält je Bauteil vier Paare aus Durchmesser und Teilung in mm. Netz, Lasten, Auflagerreaktionen und Belege bleiben beim Ursprungsstand. Die Lagensuche prüft die tatsächliche Verlegung. Die erneute Berechnung liest die Schnittgrößen aus dem aktualisierten Gebäudelauf. Bei nicht erneuerbarer Fläche bleibt die Zuordnung offen. Die Bettung 40 liefert die Setzungs- und Druckprüfung. Sie erzeugt keinen zweiten Bewehrungsvorschlag.
- **Entfall**. Nur ohne angelegten Durchstanznachweis kann eine begründete und bestätigte Entscheidung mit Quelle gelten. Der Bezug umfasst die Identität, die Fläche und die Herkunft einschließlich des Laufs. Ein neuer Lauf verlangt eine neue Zuordnung. Ohne rechnerisch erforderliche Bügel bleibt der Vergleich mit dem Widerstand ohne Bügel erhalten. Ein fehlender Brandeintrag bei fehlender Prüfpflicht wird als nicht geprüft ausgewiesen.
- **Einzelstützen**. Lastfälle mit V in kN, Momenten und gegebenenfalls Entlastung aus der bestehenden Fachrechnung. Bei einem Stützdetail bleibt die Suche auf die bestätigte Plattendicke und Verlegung begrenzt. Vergleich der vier belegten Momentenhüllen mit den Widerständen in kNm/m sowie der beiden erforderlichen mit den verfügbaren Verankerungslängen in mm. Die senkrechten Schenkel werden gegen die projizierten Geraden der Flächen-, Rand- und Schubbewehrung geprüft. Berührung ist eine Kollision. Bügelform, lichte Mindestabstände, Haken, Biegeradien, Abreißbewehrung und Zulagen benötigen den räumlichen Detailbeleg.
- **DE**. [DIN EN 1992-1-1/NA:2013-04, NCI zu 6.4.5, NA.6.54.1, Tabelle NA.6.1.1 und Bild NA.6.22.1](https://www.niedersachsen.de/download/140002/Nds._MBl._Nr._3_2019_vom_24.01.2019_Anlagenband_1-Teil_1.pdf#page=130). Untergrenze aus Momentenbeiwert mal größter eingetragener Stützenkraft, Achse am Rand ausdrücklich zuordnen. Beispiel Innenstütze mit 500 kN und Stützenabständen X/Y von 6/8 m. Oben je 62,5 kNm/m auf 2,40/1,80 m Breite. Bei 62,50 kNm/m Widerstand bzw. 500/500 mm Verankerung ist η = 1. Bei 499,99 mm reicht die Verankerung nicht. Höhere Schnittgrößen bleiben maßgebend.
- **AT**. [ÖNORM B 1992-1-1:2018-01-01](https://www.austrian-standards.at/de/shop/onorm-b-1992-1-1-2018-01-01~p2354378). Nationale Parameter, Bemessungsmomente und Verteilungsbreiten aus belegter Projektgrundlage. Keine Übertragung der deutschen Beiwerte.
- **Brand**. [DIN EN 1992-1-2:2010-12, Abschnitt 5.7, Tabellen 5.8 und 5.9](https://www.niedersachsen.de/download/80806/Nds._MBl._Nr._37_2012_vom_30.10.2012_Anlagenband_37f.pdf#page=123), [DE NA:2010-12](https://www.dinmedia.de/en/standard/din-en-1992-1-2-na/132958146) und [NA/A1:2015-09](https://www.dinmedia.de/de/norm/din-en-1992-1-2-na-a1/238055501). In AT sind [ÖNORM B 1992-1-2:2011-11-15](https://www.austrian-standards.at/de/shop/onorm-b-1992-1-2-2011-11-15~p1907293), nationale Zulässigkeit und Projektwerte erforderlich. Keine Mischung mit [DIN EN 1992-1-2:2025-11](https://www.dinmedia.de/en/standard/din-en-1992-1-2/374195028). ETK und einseitig beanspruchte horizontale Platten, Verlegeachsen wie Schalenachsen. Pro m nur ganze Stäbe, Achsabstand aus der richtigen Lage, Kaltbedarf der jeweiligen Richtung. Die X- und Y-Bewehrung werden nicht addiert. Umlagerung, Weiterführung und Durchgängigkeit separat belegen. Geänderte Stützdetails bleiben offen. Der Feldschnitt belegt weder beliebige lokale Störstellen noch das gesamte Gebäude.

### Platte P-01 auf vier Ecklagern

Aus `kplan::platten_test::schale_mit_oeffnung` mit `STRUCT_PLATTE_ORDNER` entstehen in den zuvor angelegten leeren Unterordnern DE und AT je ein PLAN-Modell, ein Tragwerksstand und ein Bericht. Derselbe absolute Oberordner geht als `REBAR_PLATTE_ORDNER` an `flaechen::tests::plan_struct_rebar` und danach an `bemessung::fachbuch::str18_platte_am_ecklager_bis_ins_fachbuch`. Die beiden letzten Tests laufen gezielt mit `--ignored`. [Ecklager.cjs](Ecklager.cjs) liest den Oberordner als Argument oder aus der zweiten Umgebungsvariablen.

Synthetische Platte 5 × 4 m, Öffnung 1 × 1 m, Dicke 240 mm, 72 Dreiecke und 720 Datensätze je Land. Die getrennten Reaktionssummen betragen 114 kN für G und 38 kN für Q. Im Fall `ULS_STR-008` liegt die maßgebende Stelle in Element 18 an der ersten Dreiecksecke, Knoten 16, X/Y/Z = 5/4/3 m. Die größte Querkraft in den Elementmitten beträgt 80,848 kN/m.

| Synthetisches Länderprofil | VEd an der Ecke in kN/m | VRd,c in kN/m | η | Erste engere untere Teilung ohne zusätzlichen Schrägrissfehler |
| --- | ---: | ---: | ---: | ---: |
| DE · Bayern | 302,539 | 101,395 | 2,984 | 115 mm |
| AT · Tirol | 302,539 | 107,975 | 2,802 | 75 mm |

Alle vier Lagen Ø 12 mm, Nennteilung anfangs 125 mm. d = 199 bzw. 187 mm, kleinste Quote 0,004642 aus den tatsächlich ausgeführten Teilungen. Beim vorhandenen Vergleich nach EN 1992-1-1 Abschnitt 6.2.2 mit k = 2 und fck = 30 MPa sind CRd,c = 0,10 bzw. 0,12 hier reine Prüfdaten. Die obere Lage begrenzt die kleinste Quote weiterhin. Selbst die modellinterne Obergrenze von 2 % ergäbe nur 146,416 bzw. 175,699 kN/m. Keine der acht Varianten von 115 bis 45 mm in 10-mm-Schritten behebt die Überschreitung. Auch der Export der untersuchten Geometrie mit Zusatzstäben und Deckung enthält die Überschreitung.

Die Gegenrechnung kombiniert die Basisschnittgrößen und Knotendrehungen aus G und Q. Sie bestimmt den Drehungsgradienten über den Randfluss je Dreieck und wertet das affine Schubfeld aus dem bestehenden Schalenansatz an allen drei Ecken aus. Der Rust-Test rekonstruiert die drei Werte aus dem Flächenmittel und den zwei übertragenen Differenzen. Der dritte Differenzvektor ist die negative Summe der beiden anderen. Das Maximum der Norm eines affinen Vektorfelds auf dem Dreieck liegt an mindestens einer Ecke. Der Vergleich deckt den Softwareweg ab und validiert die Modellannahme des punktförmigen Lagers nicht.

**Ergebnis für das Bauteil**. Der Vergleich ohne Schubstahl ist überschritten. Die reale Auflagerfläche, die maßgebenden Schnitte, die Netzabhängigkeit, die örtliche Lasteinleitung und das Durchstanzen bleiben am Detail zu klären. Keine Glättung oder Umstellung auf Elementmitten. Aus den synthetischen Materialwerten folgt keine Aussage über eine konkrete Decke.

## STR-08 · Gründung und Horizontalkraft

### Gemeinsame Sohle an einer Ecke oder einem T-Stoß

Für genau zwei überlappende Vorschläge auf gleicher Höhe mit gleicher Dicke, gleichen Wichten, Wasserstand und Faktoren vergleicht der Lauf die zugeordneten Kombinationen. Ein Knoten zählt einmal. Die Vorprüfung setzt eine [starre Sohle mit linearer Druckverteilung](https://www.fhwa.dot.gov/engineering/geotech/pubs/010943.pdf#page=127) voraus. Sie ist eine Gleichgewichtsrechnung für beide Länder, keine nationale Widerstandsprüfung.

Fläche, erste und zweite Flächenmomente beider Rechtecke werden addiert und die des Schnittpolygons einmal abgezogen. N enthält die flächige Zusatzlast nur auf der Vereinigung. Mx und My beziehen sich auf deren Schwerpunkt. Für p = N/A + b x + c y in Schwerpunktkoordinaten folgen b und c aus ∫xp dA = My und ∫yp dA = −Mx. Die Extremwerte liegen an Ecken. Negative Werte schließen Vollkontakt aus. Teilkontakt der gemeinsamen Sohle, weitere überlappende Fundamente, Bodenwiderstand und die gemeinsame Bewehrung bleiben gesondert zu prüfen.

Kontrollfall mit den Rechtecken [0,4] × [−1,1] und [−1,1] × [0,3] in m. Die Vereinigung hat 13 m². Ein linearer Druck von 100 + 2X − 3Y kPa in globalen Achsen ergibt 1 305,5 kN und 89 bis 111 kPa.

### Deutschland · Teilkontakt und Torsion

[DIN EN 1997-1/NA:2010-12](https://www.dinmedia.de/en/standard/din-en-1997-1-na/135236447) und [DIN 1054:2021-04](https://www.dinmedia.de/de/norm/din-1054/335418422). Beispiel Bayern. Alle Bodenwerte und Faktoren sind Testeingaben. Horizontale starre Rechtecksohle 4 × 2 m, Dicke 0,50 m, Einbindetiefe 1 m, Grundwasser 0,75 m über Sohle. Wichten Beton, Boden trocken, gesättigt und Wasser 24, 18, 20 und 10 kN/m³. Faktoren für Eigenlast, Überdeckung und Auftrieb jeweils 1. Lasten am Sohlenbezugspunkt. Druck positiv als N, globale Vertikalkraft nach oben positiv.

1. N = 488 + 96 + 76 − 60 = 600 kN. My = 600 kNm ergibt ex = 1 m. Dreieckige Pressung von x = −1 bis +2 m mit Spitze 200 kPa. 6 m² in Kontakt, 2 m² druckfrei.
2. Wirksame Fläche für den Vergleich mit dem Gutachten (4 − 2 × 1) × 2 = 4 m². Mittlere wirksame Pressung 150 kPa. Der synthetische Widerstand von 150 kPa gilt nur für die eingetragenen Maße und H/N ≤ 0,02. η = 1 für diesen Vergleich. Bereits bei 4,001 m Länge fehlt die Deckung durch das Gutachten.
3. Hy = 10 kN, Hx = 0, Mz = 25 kNm. T = Mz − ex Hy + ey Hx = 15 kNm. Der kombinierte Torsions- und Gleitwiderstand ist offen. Eine erfüllte Druckprüfung genügt nicht.

### Österreich · Setzung und Abheben

[ÖNORM B 1997-1-1:2021-06-01](https://www.austrian-standards.at/en/shop/onorm-b-1997-1-1-2021-06-01~p2580313) und [ÖNORM B 1997-1-2:2021-08-15](https://www.austrian-standards.at/de/shop/onorm-b-1997-1-2-2021-08-15~p2590174). Beispiel Tirol, quasi-ständig. Gleiche Geometrie, Wichten und Wasserlage, zentrisch 200 kN abwärts. N = 312 kN, p = 39 kPa. Synthetisches ks = 10 000 kN/m³. Eigene Setzung 3,9 mm. Gleichmäßiger externer Zusatz 2,1 mm ergibt 6,0 mm. Grenzwert 10 mm ergibt η = 0,60. Gesamtsetzung des Nachbarpunkts 3,0 mm. Differenz 3,0 mm bei 3,0 mm Grenze ergibt η = 1. Neuer Lauf, andere Lasten oder Abmessungen entwerten die Zuordnung. Für 300 kN aufwärts verbleiben 188 kN Zugbedarf. Es wird keine Druckfläche angesetzt.

Die schmale Schnittstelle für Nachbarsetzungen erfasst Quelle, Vergleichspunkt, gleichmäßige Zusatzsetzung, gesamte Vergleichssetzung, zulässige Differenz und Bezug je Gebrauchslastfall. Nur den **zusätzlichen** Anteil aus einer belegten Rechnung eintragen. Im Gesamtmodell bereits enthaltene Setzungen dürfen nicht nochmals addiert werden. Räumliche Wechselwirkung, differenzielle Zusatzneigung, Hebungen, HYD, UPL, Rückverankerung und kombinierter Reibungswiderstand sind so nicht nachgewiesen.

### Torsion am Stützenfuß

Die Torsion am Stützenfuß und die Resttorsion am Druckmittelpunkt der Sohle haben verschiedene Bezugspunkte. Für zwei gleich steife, symmetrische Anschlusspunkte mit belegtem Widerstand je Punkt ergibt sich aus dem statischen Gleichgewicht die halbe Horizontalkraft je Punkt und quer zur Verbindung ein gegenläufiges Kräftepaar ±T/a. Für a = 0,20 m in Y, T = 5 kNm und Hx = 20 kN folgen +35 und −15 kN in X. Ein belegter Grenzwert von 25 kN reicht bei η = 1,4 nicht aus. Die Aufteilung gilt nur im ausdrücklich gewählten Modell. Die Interaktion der übrigen Lastanteile ist für den angegebenen Widerstand zu belegen. Torsion im Betonkörper und in der Schubfuge bleibt offen.

### Lastpfad und Streifen

Je Kombination erfolgen Rückdrehung der lokalen Kräfte und Transport von Mz zum selben Ursprung. Vergleich von Hx, Hy, V und Mz mit den erfassten Lagerreaktionen. Eine fehlende oder doppelte Zuordnung sperrt die betroffenen Vorschläge. Der Vergleich erfasst die Lager außerhalb der räumlichen Bettung. Rein seitliche Halter mit H oder Mz bleiben auch bei gegenläufigen Reaktionen offen, bis ihr eigener Lastpfad nachgewiesen ist. Er ersetzt keine Prüfung der Aussteifung des Oberbaus.

Für gleich hohe, sich überschneidende Rechtecke wird die Schnittfläche einmal abgezogen. Zwei 2 m breite Streifen der Längen 4 und 3 m ergeben im Test 13 m² an der Ecke und 12 m² am T-Stoß. Der Schwerpunkt folgt aus den ersten Flächenmomenten. Ein gemeinsamer Wandfußknoten wird nur einmal gezählt. Der Paarvergleich ist kein Ersatz für die gemeinsame Druckverteilung, Längsbiegung und Stoßbewehrung. Die Querbiegung der Einzelstreifen läuft über den bestehenden Kragarmnachweis.

## Kontrollweg

`node Plan-Rust/Test/STR-18/Gegenrechnung.cjs` prüft 24 Sollwerte separat, darunter die Integration des vorgegebenen dreieckigen Druckfelds und die Summation über Einheitsquadrate. Die Beispiele enthalten keine realen Projektdaten. Auch erfolgreiche Softwaretests sind keine unabhängige fachliche Prüfung.

## Holz, Stahl und Mauerwerk

**Holzbau**. Die verwendeten Plattenansätze bleiben auf DIN EN 1995-1-1:2010-12 mit A2:2014-07 und [DE NA:2013-08](https://www.dinmedia.de/de/norm/din-en-1995-1-1-na/188145635) bzw. ÖNORM EN 1995-1-1:2019-06-01 mit [AT B 1995-1-1:2023-08-15](https://www.austrian-standards.at/en/shop/onorm-b-1995-1-1-2023-08-15~p2670783) und die im Projekt belegte [Produktgrundlage](https://www.klh.at/wp-content/uploads/2019/07/klh-eta-de.pdf) begrenzt. Für breitere Randrippen der Holztafel ist ein belegter Geltungsbereich der beiden Endanker nötig. Die vorhandenen Zug-, Druck- und Steifigkeitsprüfungen bleiben wirksam. Querdruck an Linienlagern erfordert Auflagertiefe, kc,90 und fc,90,k mit Beleg. Einzellager, gemeinsam genutzte Auflager und Abheben separat nachweisen.

Für Brettsperrholz sind die zusätzlichen Vergleiche an Bauteil, Land, Region, Aufbau, Lauf und belegte Lastfälle gebunden. Aus einer externen Rechnung stammen fmin/f1 in Hz, Nachgiebigkeit/Grenze in mm/kN, Spitzenbeschleunigung/Grenze in m/s² und die erforderliche/nachgewiesene Branddauer in min bei gleicher Leistungsklasse. Jeweils dimensionsloser Quotient, η > 1 überschreitet die Vorgabe. Ein solcher Beleg gilt nicht für andere Plattentypen. Eigenfrequenz, Anregung, Dämpfung, Abbrand, Klebefugen, Schutz und Restquerschnitt werden daraus nicht berechnet.

**Stahlbau**. Die nationalen Ausgaben und Parameter zu EN 1993-1-8, EN 1992-1-1 und [EN 1992-4](https://www.dinmedia.de/de/norm/din-en-1992-4/257459182) sowie Montage und Produktnachweis sind am Stahlfuß einzugeben. Die Suchreihe ist keine Zulassung. Ein eigener Steifigkeitsbeleg für die Variante bindet genau einen HPM-L-Durchmesser, die Platten- und Lochmaße sowie die Ausgangsdaten einschließlich Nähte und Lagerlasten. Die Platten-, Kontakt- und Ankerrechnung bleibt erforderlich. Für andere Ankersysteme bleibt es beim eingetragenen Produkt.

Für Blechträger mit unveränderten Steifen, Nähten und Lastplatten kann genau ein weiteres Profil mit Beleg zugeordnet werden. Die Vergleichsrechnung läuft mit neuer Steifigkeit, den Lasten der Ausgangsrechnung und dem bestehenden linearen Löser. Der Gebäudelauf muss anschließend die tatsächlichen Eigenlasten und die Folgewirkungen neu bestimmen. Unpassende Mcr-Vorgaben, abweichende Halterungen, erforderliche Steifigkeitsabminderungen, Lastumlagerung und offene nationale Ergänzungen bleiben Sperrgründe. Keine automatische Übertragung auf die neuere [deutsche Anschlussnorm](https://www.dinmedia.de/de/norm/din-en-1993-1-8-na/399328810) oder andere österreichische Ausgaben. Für AT ist die [nationale Anschlussregel](https://www.austrian-standards.at/en/shop/onorm-b-1993-1-8-2006-10-01~p1521609) für das Projekt festzulegen.

**Mauerwerk**. Die Wandrechnung verwendet DIN EN 1996-1-1:2013-02 mit [DE NA:2019-12](https://www.dinmedia.de/de/norm/din-en-1996-1-1-na/315176771) oder ÖNORM EN 1996-1-1:2013-01-01 mit [AT B 1996-1-1:2016-07-01](https://www.austrian-standards.at/en/shop/onorm-b-1996-1-1-2016-07-01~p2432198). Der örtliche Sturz ist ein [gelenkig gelagerter Einfeldträger](https://engineeringstatics.org/pdf/statics.pdf#page=297). Drucklasten q über der gesamten Stützweite L und P an der Stelle a ab links. A = qL/2 + P(L−a)/L, B = qL/2 + Pa/L. M(x) = Ax − qx²/2 − P max(0,x−a). Prüforte sind die Laststelle und die im jeweiligen Abschnitt liegenden Nullstellen der Querkraft. Der Vergleich benötigt belegte MRd und VRd für die gleichzeitige Beanspruchung. Bei L = 4 m, q = 2 kN/m und P = 8 kN bei a = 1 m folgen A = 10 kN, B = 6 kN und Mmax = 9 kNm.

Je Öffnung und STR-Fall genau ein linkes und rechtes Gegenlager mit gleicher Eingabe. Übernahme als Anteil der bereits vorhandenen Wandkopfkraft. Last nicht nochmals auf das Gebäude aufbringen. Keine automatische Bogenwirkung. Die Einleitung in den Pfeiler, anschließende Wandbereiche, Verbund, Stabilität, Verformung und abweichende Lagerungen bleiben gesondert zu prüfen.

## STR-04 und STR-09 · Einwirkungen und Umbau

Nutzlasten und Wind verwenden den vorhandenen nationalen Katalog und die Fachregeln des [Lastansatzes](../STR-04/Lasten.md). Der Lauf prüft für gekennzeichnete Nutzlasten und Windstellungen die Quelle, Kategorie und mindestens einen wirksamen Faktor in einer STR-Kombination. Die vorhandene Erdbebenberechnung bleibt getrennt. ULS_SEIS und ULS_FAT sind keine regulären STR-Fälle. Für deren materialbezogene Nachweise gibt es hier keine automatische Freigabe.

Der Umbau bleibt ein Überschlag mit den bestehenden Lastannahmen der [Handrechnung](../STR-09/Handrechnung.md). Aus Standzeit und Abbruchtagen entstehen Abschnitte einschließlich Tagen ohne Unterstützung. Der Wandrest ist an den Termin gebunden. Ein entfallender Abschnitt ohne Termin fehlt in jedem Bauzustand. Die Abfangung zählt nur während der angegebenen Zeit. Ihr belegtes Eigengewicht g in kN/m wird als g/h an das vorhandene Wandmodell übergeben. Bei L = 2 m und g = 1,25 kN/m erhöht sich die ständige Fußlast von 9,2 auf 11,7 kN je Linie.

Neue Deckenausschnitte bei identischer Außenkontur und unveränderten alten Ausschnitten gehen in die Baugeometrie ein. Verschiebung, Schließung und geänderte Umrisse bleiben offen. Für die Beispiele werden weder normgerechte Bauzustandskombinationen noch eine vollständige Bauablauf- oder Aussteifungsrechnung behauptet. Stützen, Trägerwechsel, temporäre Windverbände, neue Wanddurchbrüche, untere Aufstandsfläche und Montagezustände müssen gesondert nachgewiesen werden. Für Bauausführung sind EN 1991-1-6 und der eingeführte nationale Anhang projektbezogen zu prüfen. Für Österreich siehe [Austrian Standards](https://www.austrian-standards.at/de_copy/shop/onorm-b-1991-1-6-2006-01-01~p1493735).

## Softwareprüfungen vom 1. Januar 2027

[Gegenrechnung.cjs](Gegenrechnung.cjs) prüft 29 Kontrollwerte aus Lasten, Momenten, Setzungen und Geometrie. Der Generator für P-01 und der anschließende Bewehrungstest mit den acht Varianten je Land liefen erfolgreich. Die neue Vorprüfung verwendet den gleichen Querkraftvergleich am ermittelten Schnitt. Sie verwirft Varianten, die bereits bei der Obergrenze für ρl oder bei der tatsächlich verlegten Teilung scheitern. Ein verbleibender Kandidat braucht weiterhin die vollständige Rechnung.

Der abschließende gezielte Lauf für `tragwerk` bestand 102 Tests in 40,61 Sekunden. Die frühere Suche war allein für den Plattenfall nach mehr als 30 Minuten abgebrochen worden. Im abschließenden Lauf verweigerte das Fachbuch die Übernahme für P-01 in DE und AT und ließ den Stand unverändert. Die Ausnutzung der Ausgangsbewehrung beim Querkraftvergleich ist getrennt von der Ausnutzung einer verworfenen Suchvariante zu lesen. Auch der Fall mit veraltetem Lastansatz ist geprüft. Er endet vor der ersten Rechnung mit dem Hinweis auf die nötige neue Bestätigung.

Die Prüfungen umfassen Fachmodule und die Vorschau im Nachweisplan. Der zusätzliche Eingabeweg für Abbruchtage, Standzeiten und Eigengewicht im PLAN-Hauptprogramm sowie die dortigen Agentenaufträge wurden in diesem Zweig nicht als Programm gebaut oder ausgeführt. Die Prüfung von `tragwerksumbau::` im Hauptprogramm steht für die Integration aus. Die fachliche Freigabe und unabhängige Prüfung der nationalen Ansätze bleiben offen.

### Eigene Nachprüfung der Koordination zum Trägeraustausch

Der Sammellauf für die Bewehrung bestand 29 Tests. Sechs zusätzlich aktivierte Austauschtests brachen vor der Rechnung ab, weil `REBAR_ABGLEICH` fehlte. Die Koordination führte sie danach mit demselben Testprogramm einzeln über `--ignored --exact` in folgender Reihenfolge aus. Alle sechs Protokolle weisen jeweils einen bestandenen Test aus.

1. `bemessung_austausch`
2. `ermuedung_austausch`
3. `endauflager_austausch`
4. `zeit_austausch`
5. `zwang_austausch`
6. `traeger_und_deckung`

Die frische Arbeitskopie von `STRUCT-REBAR-TEST` enthielt anfangs nur `Bewehrung.json` sowie unter `Bemessung/DE` und `Bemessung/AT` jeweils `Traeger.kplan`, `Bericht.json` und `Tragwerk.json`. Alle sieben Quelldateien blieben unverändert. SHA-256 des Testprogramms `126F1AFCED709B6934310A866223E063D2E719F51034BD2116205AE7FCF206B2`. Die Nachprüfung bestätigt den Datenaustausch. Fachliche Restpunkte in den Ergebnissen gelten weiterhin.
