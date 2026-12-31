# Gemeinsame Prüfung von Bauphysik und Arbeitsplatz

## Ein Gebäude, ein Entwurf

**Aus der Werkplanung** ein Fenster anklicken und oben **Bauphysik** wählen. Hat PLAN ein eindeutiges Gegenstück, sind Raum und Öffnung bereits ausgewählt. Die Zuordnung vergleicht Raum, Wand, Öffnung und den im Plan hinterlegten Objektschlüssel. Eine Tür zwischen zwei Räumen hat zwei Raumseiten. Zur Kontrolle dieselbe Tür von beiden Seiten wählen, speichern und die Datei wieder öffnen.

**Vom Raum aus** im Projektbaum, in der Raumliste oder im Grundriss auswählen. Die Suche in der Liste bleibt beim Wechsel erhalten. Liegt der Raum außerhalb des Filters, führt **Auswahl** zur ungekürzten Liste. **Raum** passt die Zeichnung auf den gewählten Raum ein. Mit dem Mausrad vergrößern, mit gedrückter Maustaste verschieben und mit **Alles** zum Geschoss zurückkehren. Über **Offene Treppe · Nachbarraum** sind die Räume erreichbar, die mit dem ausgewählten Raum eine tatsächliche Öffnung in der Decke teilen. Der geometrische Querschnitt liefert keinen Luftstrom. Dessen Größe und Richtung brauchen eine eigene Eingabe.

Die Maßleiste gilt für die Ansicht. Zum Ändern der Fensterbreite das Maß im Formular benutzen.

**Zum Modell zurückkehren** über **Im Plan zeigen**. Der Entwurf bleibt offen. **Zur Bauphysik** führt wieder in die Bearbeitung. Vor dem Wechsel eine angefangene Breitenänderung prüfen oder zurücksetzen. Eine ungeprüfte Eingabe darf beim Auswählen eines anderen Raums ebenso wenig verloren gehen wie beim Wechsel der Variante. Eine inzwischen geänderte PLAN-Revision erfordert eine neue Zuordnung.

**Anordnung merken** speichert für die Bauphysik die gewählte Variante, den Raum, die Öffnung, das Verfahren, die Anschlusslinie und den Ausschnitt. Bei einem anderen Projekt, einer anderen Modellfassung oder einer neuen Auswahl gilt die alte Zuordnung nicht mehr. Die Anordnung speichert keine ungeprüften Eingabewerte. Ein vorhandener Fachentwurf hat beim Laden Vorrang.

## Wärmebrücken am Modell

Unter **Gebäudehülle → Anschlüsse** die konkrete Linie wählen. **In der Bauphysik öffnen** sucht dieselbe Strecke neu. Das funktioniert auch aus der Anschlussliste der Analyse. Die Zuordnung vergleicht Raum, Geschoss, Bauteile sowie Anfang und Ende im Raum. Bei identischen Endpunkten ist die Laufrichtung unerheblich. Bei geteilten oder nicht eindeutigen Strecken bleibt die Quelle offen.

**Anschluss am Modell · 2D** zeigt die gewählte Linie, ihre Länge und die betroffenen Räume. **Raum auswählen** setzt den räumlichen Bezug wieder auf diese Stelle. Automatische Schnitte erfordern eine unterstützte Anschlussart und passende Schichten. Am Fenstersturz reicht die Öffnungsbreite allein dafür nicht aus. Ein eigener Schnitt lässt sich unter **Temperaturfeld · FEM** eingeben.

Ein pauschaler Flächenzuschlag in W/(m²K), ein längenbezogener ψ-Wert in W/(mK) und der resultierende Leitwert in W/K sind drei verschiedene Größen. Im Fachformular für die gewählte Variante die Einzelwerte einschalten. **Mit dem PLAN-Kennwert verknüpfen** erscheint, wenn für den ganzen Typ ein passender Wert aus der Gebäudehülle vorhanden ist. Die Zuordnung umfasst alle genannten Linien. Die Oberfläche zeigt dafür die gemeinsame Länge und den Leitwert. Vorhandene eigene Angaben bleiben erhalten. Einen verknüpften Wert kann man über **Als eigenen Wert bearbeiten** ablösen und eine eigene Quelle eintragen.

Jedes erneute Laden prüft die Quelle und die zugehörigen Strecken. Ein geänderter Wert gilt für die verknüpfte Variante. Bei fehlender Zuordnung bleibt der Typ offen. Die Eingaben werden erst mit **Übernehmen** gespeichert. Ein Studienimport, der die Wärmebrücken ersetzt, löst die Verknüpfung in der Zielvariante. Die Bauphysik schreibt keine Kennwerte ungefragt in die Gebäudehülle zurück.

## Referenzen

| Ausgangspunkt | Bedienung | Erwartetes Ergebnis |
| --- | --- | --- |
| Wohnhaus, EG, R 04 | F13 an W3 wählen, die Breite von 2,51 auf 3,00 m ändern und die Vorschau prüfen | Die Öffnung wächst bei 2,26 m Höhe um 1,1074 m². Bei 16,38 m² Wandfläche brutto bleiben 9,6000 m² opak. Der gezeichnete Plan bleibt bis zur Übernahme im Ausgangsstand. |
| Wohnhaus, R 04 über der Treppe | Bodenfläche und Volumen zwischen Raumliste, Fachmodell und Zonendaten vergleichen | Die Fläche der Treppenöffnung ist von der Bodenfläche abgezogen. Für die Luft zählt auch der Raum über der Treppe. Das ergibt bei 2,73 m Höhe rund 104,38 m³ Luft. Der Ansatz allein über die Bodenfläche ergäbe 93,84 m³. |
| Treppenöffnung bei versetzten Raumgrenzen | Im 4 × 4 m großen Geschoss Feldmitte 2 × 2 m öffnen. Trennwand über der Decke 0,50 m versetzen | Zwischen links unten und rechts oben sind 1 m² offen. Ohne Versatz sind es 0 m². Die Summe über alle Paare ist 4 m². Die Geschossdecke hat 12 m². |
| Wohnhaus, geänderter Raum | Altes Luftvolumen mit einer erneuerten Prüfsumme übergeben | Die Zuordnung wird abgelehnt. Energie und Schall brauchen den aktuellen Raum. Die Rechnung am unveränderten Wärmebrückendetail behält ihre eigene Gültigkeit. |
| Zonenprüfhaus, F13 | Fenstersturz aus der Gebäudehülle öffnen. In der Fachrechnung die seitliche Laibung prüfen | Andere Höhe oder andere Lage führt zu keiner automatischen Ersetzung. Der Sturz misst 2,51 m. Ohne Einbaudetail bleibt der automatische Schnitt gesperrt. |
| Zwei Räume | Vier Außenecken zu je 2,50 m, 0,08 und danach 0,12 W/(mK) in PLAN, zuletzt Maßbezug wechseln | Variante A liefert 0,80 und 1,20 W/K für die vier Ecken. Variante B bleibt unverändert. Beim Wechsel auf das Außenmaß entfällt die Zuordnung. Ohne restliche Einzelwerte bleibt die Gesamtbilanz der Wärmebrücken offen. |
| Mehrfamilienhaus, EG | Bodenfläche und Volumen mit dem [Prüfblatt BIM-30](../BIM-30/Pruefblatt.csv) abgleichen | 91,0888 + 24,8504 + 75,2104 + 29,8768 + 3,4496 = 224,4760 m². Nach Abzug der Treppenöffnung bleiben 216,3120 m² Boden. Mit der Luft über 2,60 × 3,14 m ergeben sich bei 2,73 m Höhe 612,81948 m³. |
| Hotel, EG, E.19 | In der Energieansicht Restaurant wählen und in die Bauphysik wechseln | Derselbe Raum mit rund 100,89 m² und 319,82 m³ ist ausgewählt. Das bloße Navigieren legt keine gespeicherte Fachstudie an. |
| Hotel, 1. OG | Einen anderen Raum wählen, im Plan zeigen und zurückkehren | Geschoss, Tabelle und Fachformular zeigen denselben Raum. Der Entwurf bleibt erhalten. |
| Büro | 80 und 160 mm Dämmung für die ganze Hülle vergleichen, dann beide auf 80 mm setzen | Rund 3.754,49 kWh Differenz beim Transmissionsverlust im Referenzfall. Gleiche Eingaben ergeben null. Der Wert gilt für das Gebäude und den angesetzten Zeitraum. |

Die Treppenöffnung wirkt ausschließlich mit ihrer Schnittfläche im betreffenden Raum. Die Grundfläche von Schornsteinen bleibt abgezogen. Bei gedämmtem Schrägdach steuert die bereits vorhandene Dachgeometrie das Volumen. Die Zonenübergabe erhält den Wert aus dem gemeinsamen Modell. Bereits gespeicherte Berechnungen mit geändertem Modellbezug sind neu zu prüfen.

### Von den thermischen Zonen zur Stundenrechnung

Im Referenzwohnhaus den Vorschlag unter [Thermische Zonen](../ENE-01/Thermische-Zonen.md) prüfen und übernehmen. W6 und W59 schließen im Erdgeschoss jeweils innerhalb desselben Raums ab. Die Wand bleibt als Innenbauteil im Fachmodell erhalten. An ihrer Spitze beginnt nur dann eine offene Stelle, wenn die geometrische Zuordnung fehlt oder die Hülle dort wirklich offen ist. PLAN vergleicht Wandnummer, Geschoss und genaue Lage des Abschnitts. Eine andere Problemstelle an derselben Wand bleibt erhalten.

Die Stundenprobe zum Stand `c0589558` lief mit denselben Eingaben für beide Varianten durch **Raumklima und Energie**. Der Prüffall verwendet das Beispielwetter von Bozen für 24 Stunden, bestätigte thermische Zonen und die ursprünglichen Raumprofile des Modellhauses. Beide Varianten ergaben je 14 × 24 = 336 Raumstunden und eine Summe von 99,070910 kWh Heizwärme. Die Differenz zur Gebäudesumme musste unter 0,000001 kWh bleiben. Das ist eine Kontrolle der internen Bilanz. Daraus folgt kein Jahresenergiebedarf.

Im Zweiraumfall steht bei 2,50 m Raumhöhe und 10 cm Wanddicke eine 1,50 m lange Innenwand ab der äußeren Wandachse in den Raum. Sie erzeugt einen Hinweis mit Sprung zur Stelle. Ein gleich langes Stück auf der Außenseite erzeugt einen offenen Befund mit eigener Sprungmarke. Die Kontrollpunkte liegen bei y = 1,20 und 3,80 m. Über **Offene Punkte → Zeigen** beide Ziele einzeln prüfen.

### Vergleich der drei größeren Gebäude

Der Abgleich mit dem bisherigen Transmissionsmodell verwendet in beiden Kernen dieselben Schichtkennwerte, Randbedingungen und 22 500 Kelvin-Stunden. Die Wärmeverlustkoeffizienten bei 80 und 160 mm Dämmung wurden je Variante verglichen. Beim Kontrolllauf mit 80 mm auf beiden Seiten ist die Differenz in allen drei Gebäuden null. Die Spalten mit Anschlusslinien und Wärmeverlustkoeffizient beziehen sich auf das Ausgangsmodell. Die Lüftung und das zeitabhängige Verhalten erfordern eigene Berechnungen.

| Gebäude | Räume | Linien | Länge in m | H in W/K | Differenz bei 80 und 160 mm in kWh |
|---|---:|---:|---:|---:|---:|
| Büro | 80 | 682 | 1 603,4950 | 1 489,1947 | 3 754,4932 |
| Mehrfamilienhaus | 68 | 337 | 759,3450 | 709,1546 | 2 312,0944 |
| Hotel | 121 | 532 | 1 214,4250 | 1 183,6573 | 3 660,9615 |

### Mit dem Schacht das Geschoss wechseln

Im Büro den Aufzugsvorraum 0.11 im Erdgeschoss wählen und **Bauphysik** öffnen. Unter **Schacht · Nachbarraum** steht der Raum 1.15 im ersten Obergeschoss. Beim Wechsel folgen das Fachformular und der Ausschnitt dem ausgewählten Schacht. Ein noch in Bearbeitung befindlicher Wert muss zuerst geprüft oder zurückgesetzt werden.

PLAN vergleicht die lichte Kontur und die zugeordnete Öffnung auf allen Geschossen. Nur wenn die Kontur samt den zusätzlichen Schachtwänden eindeutig in je einem Raum liegt und die Flächen auf beiden Seiten der Decke übereinstimmen, wird die Öffnung abgezogen. Die Auswertung bildet aus der Öffnung weder eine Außenfläche noch einen Luftstrom. Die vollständig offene Zwischenplatte eines reinen Schachtraums erhält keinen Wärmedurchgang.

| Gebäude und Kontrollmaß | Lichte Kontur | Abzug je Zwischendecke | Über drei Decken |
|---|---:|---:|---:|
| [Büro](../BIM-29/Pruefblatt.csv) E1 und E2 | 2,36 × 1,86 m und 0,82 × 2,32 m | 6,2920 m² | 18,8760 m² |
| [Hotel](../BIM-28/Pruefblatt.csv) S1 und S2 | 1,80 × 2,00 m und 0,80 × 0,60 m | 4,0800 m² | 12,2400 m² |
| [Mehrfamilienhaus](../BIM-30/Pruefblatt.csv) T6 | 1,76 × 1,96 m | 3,4496 m² | 10,3488 m² |

Jede der 15 Öffnungen ist einmal gezählt. Zur Kontrolle vergleicht PLAN jede Fläche getrennt von oben und von unten mit einem Modell ohne Schachtöffnungen. Die Summe der äußeren Horizontalflächen muss gleich bleiben. Eine einseitig um einen Zentimeter veränderte Öffnung und ein freier Luftraum ohne Schachtzuordnung bleiben offen.

**Bezugsfläche, Boden und Luft** haben unterschiedliche Aufgaben. Die flächenbezogenen Raumprofile folgen der Bezugsfläche aus dem Raumbuch. Bei einem Schacht zeigt die Bauphysik zusätzlich die Bodenfläche nach Abzug der horizontalen Öffnungen. Im Mehrfamilienhaus sind im EG alle 3,4496 m² des Schachts offen. Der Zwischenboden hat dort 0 m², die Luft innerhalb der lichten Höhe 3,4496 × 2,73 = 9,417408 m³.

Im Büro stehen zusätzliche Schachtwände innerhalb des Aufzugsvorraums. Je Geschoss beanspruchen sie nach Abzug der Tür (2,76 × 2,26 − 2,36 × 1,86) × 3,09 − 0,90 × 2,10 × 0,20 = 5,332320 m³. Bereits im Grundriss vorhandene Schachtwände sind durch die Raumkontur berücksichtigt. Die Grube am untersten Halt ist eine Bodenöffnung ohne Verbindung zu einem Nachbarraum. Der Vergleich bilanziert die Hülle in der Bodenebene und das Luftvolumen innerhalb der lichten Geschosshöhe. Für Grube und Überfahrt außerhalb dieser Höhe ist eine gesonderte Beurteilung notwendig. Das Verfahren setzt bei diesen Beispielen keine eigenständige Luftströmung durch den Aufzugsschacht an.

Eine zwischen zwei Räumen verlaufende Schachtwand, die unklare Zuordnung einer Öffnung oder eine in einen Raum darunter ragende Grube erfordert eine Klärung. Rücksprünge, frei gezeichnete Lufträume und Teilgeschosse sperren bei betroffenen Räumen weiterhin die Stundenrechnung. Die Geometrieprüfung erteilt keine fachliche Freigabe.

### Stundenbilanz für vier Gebäude

Zum Stand `e670f391` hat PLAN alle vier Referenzmodelle über denselben Auftrag **Raumklima und Energie** berechnet. Für jedes Gebäude haben Variante A und B in dieser Gegenprobe die gleichen Eingaben. Die Heiz- und Kühlwerte der Tabelle gelten jeweils für **eine Variante und einen Tag** mit dem Beispielwetter von Bozen. Die Raumtemperaturen und die operativen Temperaturen sind für jede Stunde vorhanden und endlich.

| Gebäude | Räume | Raumstunden | Heizen in kWh | Kühlen in kWh |
|---|---:|---:|---:|---:|
| Wohnhaus | 14 | 336 | 99,070910 | 0,000000 |
| Büro | 80 | 1920 | 576,503702 | 0,000000 |
| Mehrfamilienhaus | 68 | 1632 | 234,164057 | 0,000000 |
| Hotel | 121 | 2904 | 418,180170 | 0,000000 |

Bei 283 Räumen, 24 Stunden und zwei Varianten werden 13.584 Raumstunden geprüft. Die Abweichung zwischen den aufaddierten Einzelstunden und dem ausgewiesenen Ergebnis des Gebäudes blieb für Heizen und Kühlen unter 0,000001 kWh. Die Kühlwerte des gewählten Tages erlauben keine Aussage über den Sommer oder über eine Kühllastspitze.

Zum Wiederholen die Prüfungen `wohnhaus_raumhohe_innenwaende_und_energiebilanz`, `stundenrechnung_der_drei_grossen_referenzgebaeude` und `schachtabzug_in_beiden_richtungen` mit `--show-output` ausführen.

### Trittschall, Nachhall und Fugen an der Decke von R04

Im Wohnhaus R04 wählen, **Schall** öffnen und das trennende Bauteil sowie die Richtung vom Sender zum Empfänger kontrollieren. Für die Prüfwerte im Folgenden gibt es keine Produkt- oder Normfreigabe. Der Aufruf `--bp-feldvergleich --modell` verwendet dazu ein eigenes Beispiel mit sieben Oktaven.

| Schritt | Unabhängiger Vergleich |
|---|---|
| Decke und Raum | Aus dem Schalldämmmaß 45 dB des Trennelements, seiner Fläche S und der Absorptionsfläche A folgt im Prüffall die Pegeldifferenz D = 45 + 10 log₁₀(A / S) dB. |
| Raumnachhall | Den diffusen Rechenwert bei 500 Hz mit 0,161 × V / A vergleichen. Für V zählt die gesamte Raumluft einschließlich des Anteils über der Treppenöffnung. |
| Trittschall | Bei 500 Hz mit 68 dB + 10 log₁₀(10 m² / A) beginnen. Der als Prüfwert ausdrücklich eingegebene Belag senkt den Pegel in allen sieben Oktaven um 12 dB. Der diffuse Nachhallwert bleibt dabei unverändert. Ohne das Eingangsspektrum muss der Trittschall in allen Oktaven offen sein. |
| Fugenweg | Unter **Flanken, Fugen und Umwege je Raumpaar** die Decke wählen. PLAN trägt Sender, Empfänger und Kennung des Bauteils ein. Erst die Quelle und die gesondert bestimmte Pegeldifferenz pro Oktave machen den Weg auswertbar. Der Sprachwechsel darf denselben Vorschlag kein zweites Mal anlegen. |

Das Beispiel vergleicht zwei voneinander unabhängige Nebenwege am gleichen Raumpaar. Das Treppenhaus trägt 50 dB bei, die Fuge 60 dB. Bei 500 Hz ergibt sich für die gemeinsame Pegeldifferenz −10 log₁₀(10^(−D/10) + 10⁻⁵ + 10⁻⁶) dB. Der Direktanteil bleibt gleich. Bei 63 Hz fehlt im Beispiel die Angabe zum Treppenhaus, bei 1 000 Hz die Angabe zur Fuge. Beide Summen bleiben offen.

Beim Vergleich im gemeinsamen PLAN-Stand `f0638d87` hatte R04 ein Volumen von 104,3799 m³. Bei 500 Hz betrug A 21,4735 m² und die diffuse Nachhallzeit 0,78260 s. Der Trittschallpegel sank mit dem Prüfbelag von 64,6810 auf 52,6810 dB. Bei der Übertragung von Raum zu Raum sank die Pegeldifferenz durch den zusätzlichen Fugenweg von 44,45755 auf 44,33800 dB. Die Anzeige rundet erst am Ende.

Für eine andere Richtung eigene Werte verwenden. Ein Beitrag, den das Schalldämmmaß des Bauteils bereits enthält, darf nicht erneut eingegeben werden. Die Schallrechnung übernimmt keine Werte aus dem Feuchtemodell einer Fuge. Bei einer geänderten Trennfläche die Zuordnung und die Gültigkeit des Nachweises erneut prüfen.

### Was eine Verschattung im Juli verändert

Im Referenzwohnhaus **EG · R 04** wählen und in **Bauphysik → Raumklima und Energie → Vergleich** den Abschnitt **Stunden und Zeiträume im Raum** öffnen. Im Diagramm steht die durchgezogene Linie für A und die gestrichelte für B. Klicken oder Ziehen verschiebt die gewählte Stunde. Ein Klick auf einen Höchstwert führt zum ersten Zeitpunkt, an dem die gewählte Variante diesen Wert im Ausschnitt erreicht.

**Tag der Stunde** und **Juni bis August** sind nur wählbar, wenn die Rechnung den gesamten jeweiligen Zeitraum abdeckt. Die Zeit bezieht sich auf das Stundenende in UTC. Der letzte Wert für den 10. Juli trägt daher den Zeitstempel 11. Juli, 00 Uhr UTC. Die Auswahl verändert weder die Wetterdaten noch die Modellvariante. Für den Vergleich müssen beide Ergebnisse zu derselben Raumkennung und zur selben Folge von Stunden gehören.

Für den 10. Juli 2026 verwendet die Fensterprobe 24 synthetische Wetterstunden mit einer Außentemperatur von rund 29 bis 35 °C und diffuser Strahlung. Der Kühlsollwert liegt bei 25 °C. In A hat R 04 keine Verschattung, in B beträgt sie 50 %. Alle anderen Eingaben für diese Gegenprobe bleiben gleich.

| Kennwert für R 04 | A | B |
|---|---:|---:|
| Solare Gewinne in kWh | 5,110835 | 2,555417 |
| Kühlenergie in kWh | 22,274552 | 19,800163 |

Die Tabelle verwendet die gerundeten Tageswerte aus dem Prüfprotokoll. Die Summen und Temperaturen im Fenster werden aus den ungerundeten Stundenergebnissen berechnet. Die Verschattung halbiert in diesem Beispiel den solaren Eintrag. Der Kühlbedarf sinkt um etwa 11,1 %. Daraus lässt sich weder ein Jahresbedarf noch eine Leistung für die Anlagenauslegung ableiten.

### Eine Änderung an F13 besprechen

1. Im Referenzwohnhaus das Fenster F13 an W3 wählen. Im Fachbereich Bauphysik den KI-Agenten öffnen und die Verbreiterung um 49 cm vorschlagen lassen. Die Vorschau zeigt 3,00 statt 2,51 m. Die Zeichnung bleibt im Ausgangsstand.
2. Bei offener Vorschau „Was passiert dann im Sommer?“ fragen. Der Bezug bleibt die geplante Änderung an F13. Die Öffnungsfläche wächst um 1,1074 m². Eine Aussage zur Kühlenergie braucht Wetter, Sonnenschutz, Nutzung und eine passende Stundenrechnung.
3. **Annehmen** wählen. An der Wand bleiben 9,60 m² opak. Nach der Rücknahme ist das Fenster wieder 2,51 m breit und die opake Fläche beträgt 10,7074 m².

Die automatisierte Sprachprüfung nutzt die lokale Auftragserkennung ohne externen Modellaufruf. Beim Vergleich für den Wärmedurchgang stimmten die 145 Zeilen des Auszugs mit der Fachrechnung überein. Im gezeigten Dialog sind die thermischen Zonen noch nicht übernommen. Der KI-Agent fragt nach Zeitraum und gewünschtem Ergebnis. Die Änderung an F13 bleibt bis zur Zustimmung offen. Die Rechnung mit dem synthetischen Julitag ändert die Verschattung in R 04. Sie belegt keine Änderung des Kühlbedarfs durch ein breiteres Fenster.

### Feuchterechnung mit einem frischen Profil

Beim ersten Start stellt PLAN den mitgelieferten Rechenkern im neuen Profil bereit und prüft ihn. Wählt man eine externe Datei, muss sie bereits vorhanden sein. Beim Vergleich für den Stand `83ceee6d` stimmten die 48 Zeilen zur Hygrothermik und die 26 Zeilen zur dynamischen Bauteilfeuchte mit der Fachrechnung überein. Nach dem Speichern und erneuten Öffnen der Anschlussfeuchte waren alle 1.211 Zeilen unverändert.

Der zweidimensionale Fall umfasst ein Netz aus 12 × 6 × 1 Zellen mit neun Ergebnisfeldern, der dreidimensionale Fall 30 × 16 × 12 Zellen mit 25 Feldern. Beide Rechnungen wurden zusätzlich mit der Fachanwendung verglichen. Die Werte nach dem erneuten Öffnen stimmten jeweils überein. In der Länderauswahl für Deutschland, Österreich und Italien wurden in jeweils 13 Fachgebieten nur die ausgewählten Quellen ausgegeben. Die Übereinstimmung mit dem eingebundenen Fachkern bestätigt die Übertragung. Eine unabhängige fachliche Gegenrechnung bleibt erforderlich.

### Vom Prüfblatt zur Zellbelegung

Für das [Referenzwohnhaus](../BIM-20/Pruefblatt.csv) gilt der Stand nach dem Umbau. Die BIM-Kennungen bezeichnen Kontrollmaße. Die Raumnummern im Projekt können anders lauten. Im Vergleichsfall sind alle Innenräume für die thermische Bilanz berücksichtigt. Der obere Abschluss ist die waagrechte Decke.

| Geschoss | Kontrollmaße | Fläche innerhalb der Raumkonturen | Boden nach Abzug der Treppenöffnung T3 | Raumluft |
| --- | --- | ---: | ---: | ---: |
| Keller | R1 + R2 + R3 | 79,8192 m² | 79,8192 m² | 217,906416 m³ |
| Erdgeschoss | R4 + R5 + R7 + U4 + R9 | 93,0310 m² | 89,1700 m² | 253,974630 m³ |
| Obergeschoss | R10 − R4 + U5 + U6 | 78,7080 m² | 74,8470 m² | 196,770000 m³ |
| **Summe** | | **251,5582 m²** | **243,8362 m²** | **668,651046 m³** |

U4 enthält den Flur und den südöstlichen Raum sowie den frei gewordenen Wandstreifen. Die zusätzliche Trennwand oben mindert die Fläche um 0,3840 m². Bei den lichten Höhen 2,73 m, 2,73 m und 2,50 m würde die Berechnung allein mit den Bodenflächen 648,458016 m³ ergeben. Die Differenz von 20,193030 m³ ist die Luft über den zwei Öffnungen von je 3,861 m².

Das sind die erwarteten Eingaben F10 und F12 des synthetischen KlimaHaus-Falls. Die veränderte Fensterbreite lässt diese beiden Zahlen unverändert. Die Fensterzeile F-13 hat bei 3,00 × 2,26 m den Wert 6,78 m². Die Prüfung kontrolliert Geometrie und Übertragung. Die unabhängige Freigabe der Jahresrechnung bleibt ein eigener Schritt.

Die Erdgeschosse der anderen Referenzen lassen sich mit [Hotel BIM-28](../BIM-28/Pruefblatt.csv) R16 × 3,17 m = 1.441,830120 m³, [Büro BIM-29](../BIM-29/Pruefblatt.csv) R19 × 3,09 m − 5,332320 m³ Schachtwände = 1.850,363472 m³ und [Wohngebäude BIM-30](../BIM-30/Pruefblatt.csv) (F1 + F2 + F3 + K8 + K9) × 2,73 m = 612,819480 m³ prüfen. Beim Hotel ergeben 100,89 × 3,17 m für das Restaurant 319,8213 m³.

### Vier lokale Rechnungen mit derselben Vorlage

Geprüft wurde die Rechenblattversion 1.3.7 im integrierten PLAN-Modell. Die Zellen F10 und F12 im Blatt mit den Objektdaten enthalten in allen vier Eingabeplänen 243,8362 m² und 668,651046 m³. Die mit 3,00 m angesetzte Öffnung F13 hat 6,78 m². Jede Auswertung umfasste 811.598 Formelauswertungen. Die zwölf Monate und die ausgewiesenen Saisonwerte stimmen in der jeweiligen Berechnung überein.

| Eingaben | Variante | Belegte Eingaben | Kennwerte | Zellfehler | Hinweise |
|---|---|---:|---:|---:|---:|
| Ohne die ergänzenden Umwelt- und Wasserangaben | A | 664 | 76 | 6 | 10 |
| Ohne die ergänzenden Umwelt- und Wasserangaben | B | 664 | 76 | 6 | 10 |
| Nature mit synthetischen Angaben | A | 844 | 82 | 0 | 9 |
| Nature mit synthetischen Angaben | B | 845 | 82 | 0 | 9 |

Ohne die ergänzenden Daten bleiben der Lebenszykluswert für das Treibhauspotenzial und fünf Wasserwerte offen. Im italienischen Durchlauf mit ergänzten Daten enthält der gespeicherte Vergleich alle sechs Werte. Die neun Hinweise betreffen Deckenflächen, versetzte Ebenen, die Kontur, vier Bauteiltypen und zwei Wärmebrückenansätze. Vor Verwendung an einem Bauvorhaben sind diese Angaben zu prüfen.

Für A ergeben die Rechenblattfelder `heat` und `cool` gerundet 27.827,29 und 1.946,21 kWh, für B 29.232,29 und 1.469,10 kWh. Beide Größen blieben nach Ergänzung der Wasser- und Umweltangaben innerhalb derselben Variante unverändert. Diese Werte stammen aus dem synthetischen Jahresfall. Der Stundenvergleich für R 04 verwendet andere Eingaben und andere Zeiträume.

### KlimaHaus ohne Netzverbindung prüfen

Für diese Aufrufe eine lokal freigegebene, unveränderte Vorlage von ProCasaClima 2022 V.1.3.7 verwenden. `KIONOV_KH_TEMPLATE` enthält den vollständigen Dateipfad, `KIONOV_KH_EXPECTED` den unabhängig kontrollierten SHA-256-Wert der Vorlage. Für jeden Lauf ein eigenes leeres Ausgabeverzeichnis in `KIONOV_BP_HOME` wählen. Der Test liest die Datei und wertet die Zellen lokal aus. Excel und Makros werden nicht gestartet.

```text
kionov-plan.exe --bp-feldvergleich --klimahaus
kionov-plan.exe --bp-feldvergleich --klimahaus --nature --italiano
kionov-plan.exe --bauphysikprobe --klimahaus --fensterprobe=2560-100
kionov-plan.exe --bauphysikprobe --klimahaus --nature --fensterprobe=2560-100
```

Die Vorlage und daraus abgeleitete Arbeitsmappen bleiben lokal. Die [Entscheidung zum experimentellen KlimaHaus-Rückimport](Integration.md) gilt getrennt von der Berechnung des Rechenblatts. Der Rückimport ist auf später verschoben und kein Kriterium für die Abnahme der Bauphysik.

## Nachvollziehen

Im Verzeichnis `Plan-Rust` mit einem eigenen Build-Verzeichnis arbeiten. Für die Fensterläufe ein eigenes temporäres Profil und ein leeres Verzeichnis in `KIONOV_BP_HOME` verwenden. Die Fensterprobe immer zusammen mit dem jeweiligen Fachschalter starten.

```text
cargo test --locked --offline -p kionov-plan --bin kionov-plan -- --test-threads=1 analyse::bauphysik:: analyse::dialog::planbild:: zonen_ohne_schornstein analysis_tabs_fit_two_desktops treppenloch_nur_bei_ueberdeckung analyse::huelle::schacht:: wohnhaus_raumbezug_und_neustart monitorwechsel_und_skalierung object_shortcuts_across_storeys_do_not_edit_the_model zonen::tests::luecke_in_der_huelle_fuehrt_zur_stelle jedes_bild_der_zonen_laesst_sich_herstellen
cargo build --locked --offline -p kionov-plan --bin kionov-plan
kionov-plan.exe --cae-probe --cae-fenster --fensterprobe=2560-100
kionov-plan.exe --cae-probe --cae-zonen --fensterprobe=2560-100
kionov-plan.exe --bauphysikprobe --fensterprobe=2560-100
kionov-plan.exe --bp-feldvergleich --modell
kionov-plan.exe --bp-feldvergleich --fachwege
kionov-plan.exe --bp-feldvergleich --laender
kionov-plan.exe --bp-feldvergleich --auftrag
kionov-plan.exe --bauphysikprobe --auftrag --fensterprobe=2560-100
kionov-plan.exe --bauphysikprobe --auftrag --sommer --fensterprobe=2560-100
kionov-plan.exe --bauphysikprobe --zeitverlauf --fensterprobe=2560-100
kionov-plan.exe --bp-feldvergleich
```

Die Bildschirmaufnahmen dokumentieren die native Oberfläche mit synthetischen Modellen. Die geometrischen und numerischen Prüfungen sind separat in den Aufrufen hinterlegt. Ein Rechner mit einem physischen Bildschirm kann das Andocken und die Rückkehr aus einem zweiten Fenster prüfen. Den Wechsel zwischen zwei echten Bildschirmen mit unterschiedlicher Skalierung muss man an entsprechender Hardware prüfen. Für eine fachliche Freigabe sind geeignete unabhängige Vergleichsfälle erforderlich.

Weiterführend sind die [Bauphysik-Integration](Integration.md), die [CAE-Arbeitsumgebung](../UX-03/CAE-Arbeitsplatz.md) und die [weiteren Funktionswege](../Funktionswege.md) dokumentiert.
