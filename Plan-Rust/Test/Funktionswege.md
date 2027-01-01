# Bedien- und Rechenwege in PLAN

## Gemeinsamer Stand am 1. Januar 2027

Im [Wohnhaus mit Anbau](STR-14/Gesamtmodell.md) tragen Bodenplatte, Anbaudach und beide Hauptdachflächen zusammen mit den Stäben und sieben Streifenfundamenten. Die früheren Werte vom 30. Dezember beziehen sich auf das damalige Vergleichsmodell. Die örtlichen Kräfte des erweiterten Hauses erfüllen die gewählten Ziele bei der Netzverfeinerung weiterhin nicht.

Nach dem Zusammenführen bestanden 30 ausgewählte Prüfungen im selben PLAN-Testprogramm.

- 13 Prüfungen zum [Gesamtmodell und Rechenstand](RECH-01/Rechenstand.md) einschließlich Übernahme des Systems, [Speicherung mehrerer Belege](RECH-01/Kompakte-Ablage.md), Wiederöffnen und Rücknahme.
- 12 Prüfungen zu [Umbau und temporärer Abfangung](STR-09/Umbauzustaende.md) einschließlich der Vorschau für Eigengewicht und Abbruchtag. Die [Ländergrenzen der Bemessung](STR-18/Fachpruefung-DE-AT.md) bleiben separat ausgewiesen.
- 5 Prüfungen zu Rückfragen, Auswahl, Fensteränderungen, Fachrollen und dem [Büroumbau mit Planfolge](KI-15-16/Bericht.md). Diese Prüfungen nutzen vorbereitete Eingaben. Die freie Zuordnung mit dem lokalen Sprachmodell ist der [nächste Schritt](KI-15-16/Wiedereinstieg.md).

## Ausgangsstand vor der Zusammenführung

Ausgangsstand der [Roadmap](../Roadmap.md) war f2905c4b mit 313 Paketzeilen. 81 waren erledigt, 187 in Prüfung, ENT-01 aktiv und 44 geplant. Die folgende Auswahl verfolgt die priorisierten Wege im Code. Die Zahlen beziehen sich auf den Ausgangsstand. Den aktuellen Status zeigt die [Roadmap](../Roadmap.html).

| Reihenfolge | Ausgangslücke und Umsetzung | Abnahme und Grenzen |
| --- | --- | --- |
| 1 · AUF-15 | Die [Suche](../Aufmasskern/src/kandidaten/flaechenbau.rs) ist um Lauf, Podest, Dach und Fronten erweitert. Über [Fachangaben](../src/laserscan/kandidaten/uebernahme.rs) gelangen auch sichtbare Rohrstücke ins Modell. | [Prüfung](AUF-15/Kandidaten.md) vom Messpunkt bis zur KPLAN-Datei, einschließlich Rücknahme. Echte, freigegebene Referenzen und Praxistest fehlen. |
| 2 · ENT-01 | Das [Raumraster](../src/moebel/planung/wege/gebaeudewege.rs) verbindet freie Flächen über Tür- und Treppenkennungen. [Entnahmen](../src/moebel/sanitaer.rs) folgen zugeordneten Objekten beim Verschieben oder Drehen. | Mit 60 cm Wegbreite Bad und obere Ebene erreichen, Badtür entfernen und neu prüfen. Nach dem Verschieben des Waschtischs Netz und Rücknahme prüfen. Versetzte oder wandgebundene Punkte bleiben unangetastet. Keine Fluchtwegbemessung. |
| 3 · STR-03/06 | Der [Probelauf](../src/tragwerkslauf.rs) nutzt den vorhandenen [Netzvergleich](../Tragwerk/src/netzpruefung/kontrolle.rs) und die [Knicklast](../Tragwerk/src/knicklast.rs). Annahmen ausdrücklich ablegen und laden. Bezugsfall im Ergebnis wählen und neu bestätigen. | Die [Netzfolge](STR-03/Netzfolge.md) ist am Referenzhaus nach zwei Paaren noch offen. Vergleich mit der analytischen Sinusplatte und [Imperfektionsvariation](STR-06/Imperfektion.md) am Eulerstab geprüft. Die unabhängige fachliche Gegenprüfung bleibt offen. |
| 4 · HEI-04 bis HEI-06 | Im [Anlagenformular](../src/netze/betrieb/formular.rs) Vor- und Rücklauf paaren, Quelle, Zeitprofile, Leistungsgrenze und Rohrwiderstände eintragen. [Rechnung](../src/netze/betrieb/rechnung.rs) nutzt projektierte Mengen und echte Netzlängen. | 7 und 3 kW je 30 min bei 5 kW Grenze ergeben 1 kWh ungedeckt. Bei 400 und 600 l/h sind 1.400 und 2.800 Pa zu vergleichen. Lastgang.csv und Abgleich.csv prüfen. Die [Pumpenprüfung](../src/netze/betrieb/pumpe.rs) interpoliert die Kennlinie bei Sollmenge und prüft je Ventil den angegebenen Kv-Bereich. Kein freier Betriebspunkt oder automatischer Produktvorschlag. |
| 5 · AUT-01 bis AUT-03 | In [Anlagen](../src/netze/betrieb.rs) sind Sensor, Aktor, Raum, Messgröße, Einheit, Zone, Istwert und Schwelle zugeordnet. | Einen Aktor aus zwei Zonen gegensätzlich anfordern. Vor Gerätetausch Vergleichsstand merken. Datenpunkte.csv zeigt bisherige Kennung, Raum, Messgröße und Einheit auch nach der Neuzuordnung. Ein veralteter Aktor verdeckt keinen Einheitenkonflikt am gültigen Sensor. Manuelle Schaltprobe ohne Geräteansteuerung. |
| 6 · HEI-02/03 | [Heizkörperfront](HEI-02/Heizflaechen.md) von Hand oder aus dem Aufmaß verorten. [Feldrohre](HEI-03/Fussbodenheizung.md) runden und an IFC und Kosten übergeben. | Verschobener Raum entwertet die Zuordnung. Unmögliche Bögen dürfen keine belastbare Menge liefern. Schrank und Heizrohr getrennt abrechnen. |

## Lokal geprüft am 30. Dezember 2026

Elf Kerntests und 29 ausgewählte App-Tests sind bestanden. Davon betreffen 19 App-Tests das Aufmaß und die Bestandsprüfung, zwei den Entwurf, drei den Tragwerkslauf und fünf die Netze. Synthetische Messflächen, Schaltproben und Regressionswerte ersetzen keine unabhängige Referenz. Im [Referenzhaus](../src/tragwerkslauf/tests.rs) ergibt sich für G ein elastischer Lastfaktor von 111,87368. Die vier freien Baukörper tragen in dieser Vergleichsrechnung weder Last noch Steifigkeit.

Im Folgelauf bestanden 19 App-Tests und drei Tragwerksprüfungen. Der [Eulerstab](STR-06/Imperfektion.md) und die [Sinusplatte](STR-03/Netzfolge.md) sind analytische Vergleichsfälle. Die Netzfolge des Referenzhauses verfehlt die gewählten Rechenziele.

Für HEI-06 wurden bei 500 l/h zwischen 13.000 Pa bei 0 und 9.000 Pa bei 1.000 l/h genau 11.000 Pa interpoliert. Nach 1.000 Pa Wegverlust bleiben 10.000 Pa. Bei Wasser mit 1.000 kg/m³ ergibt sich Kv = 0,5 / √0,1 = 1,581 m³/h, innerhalb des vorgegebenen Bereichs 1 bis 2. Bei 100 Pa Fehlbetrag gibt es keinen Kv-Wert. Außerhalb der Kurve erfolgt keine Extrapolation. Grundlagen sind die [Kv-Definition von Danfoss](https://assets.danfoss.com/documents/latest/401107/AI251186497599en-001002.pdf#page=4) und der [Betriebspunkt bei KSB](https://www.ksb.com/en-global/centrifugal-pump-lexicon/article/operating-point-1117036).

## Getrennte Prüfaufgaben

- [STR-02](STR-02/Stabmodell.md), [STR-05](STR-05/Verformung.md) und [HEI-03](HEI-03/Fussbodenheizung.md) sind in Prüfung. Die Berichte belegen Teilrechnungen. Fensterprobe und Folgekette mit geänderten Eingaben gesondert prüfen. Für STR-04/07 bleiben Lastkombinationen und Materialnachweise eigene Gegenproben.
- Der ältere AUF-15-Bericht enthielt widersprüchliche Angaben zum gemeinsamen Testlauf. Die [Freigabematrix](../Freigabematrix.md) beschreibt einen früheren Stand. Beides ersetzt keine fachliche Abnahme.
- Gemeinsamer Arbeitsplatz, Stabansicht und Bauphysik einschließlich Energiedaten liegen bei den parallelen Aufgaben. Die Fachpersonen verantworten die unabhängige Gegenrechnung und Freigabe.
