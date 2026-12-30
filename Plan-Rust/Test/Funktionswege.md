# Bedien- und Rechenwege in PLAN

Ausgangsstand der [Roadmap](../Roadmap.md) war f2905c4b mit 313 Paketzeilen. 81 waren erledigt, 187 in Prüfung, ENT-01 aktiv und 44 geplant. Die folgende Auswahl verfolgt die priorisierten Wege im Code. Die Status bleiben unverändert.

| Reihenfolge | Ausgangslücke und Umsetzung | Abnahme und Grenzen |
| --- | --- | --- |
| 1 · AUF-15 | Die [Suche](../Aufmasskern/src/kandidaten/flaechenbau.rs) ist um Lauf, Podest, Dach und Fronten erweitert. Über [Fachangaben](../src/laserscan/kandidaten/uebernahme.rs) gelangen auch sichtbare Rohrstücke ins Modell. | [Prüfung](AUF-15/Kandidaten.md) vom Messpunkt bis zur KPLAN-Datei, einschließlich Rücknahme. Echte, freigegebene Referenzen und Praxistest fehlen. |
| 2 · ENT-01 | Das [Raumraster](../src/moebel/planung/wege/gebaeudewege.rs) verbindet freie Flächen über Tür- und Treppenkennungen. [Entnahmen](../src/moebel/sanitaer.rs) folgen zugeordneten Objekten beim Verschieben oder Drehen. | Mit 60 cm Wegbreite Bad und obere Ebene erreichen, Badtür entfernen und neu prüfen. Nach dem Verschieben des Waschtischs Netz und Rücknahme prüfen. Versetzte oder wandgebundene Punkte bleiben unangetastet. Keine Fluchtwegbemessung. |
| 3 · STR-03/06 | Der [Probelauf](../src/tragwerkslauf.rs) nutzt den vorhandenen [Netzvergleich](../Tragwerk/src/netzpruefung/kontrolle.rs) und die [Knicklast](../Tragwerk/src/knicklast.rs). Annahmen ausdrücklich ablegen und laden. Bezugsfall im Ergebnis wählen und neu bestätigen. | Referenzhaus, Lastfall G mit 141 und 535 Knoten. Der größte Verschiebungsbetrag steigt von 4,304 auf 4,871 mm. Lokale Momentenspitzen ändern sich stark. Keine Konvergenzaussage. Der elastische Faktor gilt für das ideale System. Imperfektionsvariation und unabhängiger Vergleich eines einzelnen Plattenfelds fehlen. |
| 4 · HEI-04 bis HEI-06 | Im [Anlagenformular](../src/netze/betrieb/formular.rs) Vor- und Rücklauf paaren, Quelle, Zeitprofile, Leistungsgrenze und Rohrwiderstände eintragen. [Rechnung](../src/netze/betrieb/rechnung.rs) nutzt projektierte Mengen und echte Netzlängen. | 7 und 3 kW je 30 min bei 5 kW Grenze ergeben 1 kWh ungedeckt. Bei 400 und 600 l/h sind 1.400 und 2.800 Pa zu vergleichen. Lastgang.csv und Abgleich.csv prüfen. Auslegungspunkt ohne Pumpenkennlinie oder Ventilauswahl. |
| 5 · AUT-01 bis AUT-03 | In [Anlagen](../src/netze/betrieb.rs) sind Sensor, Aktor, Raum, Messgröße, Einheit, Zone, Istwert und Schwelle zugeordnet. | Einen Aktor aus zwei Zonen gegensätzlich anfordern. Nach Gerätetausch muss Datenpunkte.csv die bisherige Kennung, Einheit und offene Zuordnung zeigen. Manuelle Schaltprobe ohne Geräteansteuerung. |

## Lokal geprüft am 30. Dezember 2026

Elf Kerntests und 29 ausgewählte App-Tests sind bestanden. Davon betreffen 19 App-Tests das Aufmaß und die Bestandsprüfung, zwei den Entwurf, drei den Tragwerkslauf und fünf die Netze. Synthetische Messflächen, Schaltproben und Regressionswerte ersetzen keine unabhängige Referenz. Im [Referenzhaus](../src/tragwerkslauf/tests.rs) ergibt sich für G ein elastischer Lastfaktor von 111,87368. Die vier freien Baukörper tragen in dieser Vergleichsrechnung weder Last noch Steifigkeit.

## Getrennte Prüfaufgaben

- [STR-02](STR-02/Stabmodell.md), [STR-05](STR-05/Verformung.md) und [HEI-03](HEI-03/Fussbodenheizung.md) sind in Prüfung. Die Berichte belegen Teilrechnungen. Fensterprobe und Folgekette mit geänderten Eingaben gesondert prüfen. Für STR-04/07 bleiben Lastkombinationen und Materialnachweise eigene Gegenproben.
- Der ältere AUF-15-Bericht enthielt widersprüchliche Angaben zum gemeinsamen Testlauf. Die [Freigabematrix](../Freigabematrix.md) beschreibt einen früheren Stand. Beides ersetzt keine fachliche Abnahme.
- Gemeinsamer Arbeitsplatz, Stabansicht und Bauphysik einschließlich Energiedaten liegen bei den parallelen Aufgaben. Die Fachpersonen verantworten die unabhängige Gegenrechnung und Freigabe.
