# BIM-20 · Referenzwohnhaus

Das Referenzwohnhaus ist ein erfundenes Gebäude. Es dient dazu, viele Funktionen von PLAN an einem Modell zu erleben und zu prüfen. Es beruht auf keinem realen Projekt. Die Maße sind so gewählt, dass sie sich von Hand nachrechnen lassen. Eine technische Prüfung ist keine fachliche Abnahme. Statik, Wärmeschutz, Brandschutz und Baurecht sind nicht nachgewiesen.

Mit dem „Referenzhaus“ der Tragwerkstests hat dieses Gebäude nichts zu tun.

## Entwurf

Koordinaten in Metern, x nach Osten, y nach Süden. Der Fußboden im Erdgeschoss liegt auf ±0,00.

| Teil | Festlegung |
| --- | --- |
| Haupthaus | Achsen x 0 bis 10 und y 0 bis 9, Außenwände 36 cm |
| Geschosse | Keller 2,73 m licht, Erdgeschoss 2,73 m, Obergeschoss 2,50 m |
| Geschossplatten | 22 cm Rohdecke und 11 cm Fußboden, Dachplatte 20 cm, Umriss auf den Wandachsen |
| Innenwände | A bei y 3,50 mit 24 cm, B bei y 5,90 mit 12 cm, C bei x 6,00 im Norden und D bei x 4,00 im Süden mit je 12 cm. Der Keller hat nur A und B. |
| Treppe | Zwei gerade Läufe übereinander, je 17 Steigungen zu 18 cm, Auftritt 27 cm, Laufbreite 1,00 m, von x 3,50 bis 7,82 auf y 4,20 |
| Satteldach | 35 Grad, Überstand 50 cm rundum, First von West nach Ost |
| Anbau | Achsen x 10 bis 14 und y 4,50 bis 8,50, Außenwände 30 cm, eingeschossig, Pultdach mit 10 Grad ohne Überstand, Traufe im Osten |
| Gründung | Streifenfundamente 65 × 50 cm unter den Außenwänden, Anbau mit eigener Bodenplatte von 25 cm |

### Baustoffe

| Bereich | Wandaufbau von außen nach innen in mm |
| --- | --- |
| Keller außen | Putz 10, Dämmung 100, Stahlbeton 240, Putz 10 |
| Erdgeschoss außen | Putz 15, Dämmung 90, Mauerwerk 240, Putz 15 |
| Obergeschoss außen | Putz 20, Holzfaser 200, Brettsperrholz 120, Putz 20 |
| Anbau außen | Putz 20, Holzfaser 160, Brettsperrholz 100, Putz 20 |
| Innenwand 24 cm | Putz 15, Tragschicht 210, Putz 15 |
| Innenwand 12 cm | Putz 10, Tragschicht 100, Putz 10 |

### Öffnungen

Die Mitte ist die Lage auf der Achse. Breite × Höhe in Metern.

| Lage | Erdgeschoss | Obergeschoss |
| --- | --- | --- |
| Nordwand, x 1,80 · 4,30 · 8,00 | Fenster 1,51 × 1,385 | gleich |
| Westwand, y 1,80 · 7,40 | Fenster 1,01 × 1,385 | gleich |
| Westwand, y 4,90 | Haustür 1,135 × 2,26 | Fenster 1,01 × 1,385 |
| Ostwand, y 1,80 | Fenster 1,01 × 1,385 | gleich |
| Südwand, x 2,00 | Fenster 1,51 × 1,385 | gleich |
| Südwand, x 7,00 | Hebeschiebetür 2,51 × 2,26 | Fenster 2,51 × 1,385 |
| Wand A, x 1,50 · 8,80 | Innentür 0,885 × 2,01 | gleich |
| Wand B, x 2,00 · 8,90 | Innentür 0,885 × 2,01 | gleich |
| Ostwand, y 7,00 | Durchgang zum Anbau 1,76 × 2,135 | keine Öffnung |
| Anbau Ostwand, y 6,50 | Fenster 2,51 × 1,385 | |
| Anbau Südwand, x 12,00 | Fenstertür 1,01 × 2,26 | |

Der Keller hat je eine Innentür in Wand A bei x 1,50 und in Wand B bei x 2,00.

### Bauzustände

1. **Bestand.** Das fertige Haus mit Anbau, festgehalten als Ausgangsstand.
2. **Rückbau.** Wand B im Erdgeschoss entfällt zwischen x 5,00 und 8,00. In der Ostwand des Obergeschosses entsteht bei y 7,40 ein Durchbruch für ein Fenster von 1,01 × 1,385 m.
3. **Neubau.** Eine 12 cm dicke Trennwand mit Innentür teilt im Obergeschoss den Raum im Nordwesten bei x 3,00. Im Durchbruch sitzt das neue Fenster.

### Platz für Schacht und Aufzug

Rampen, Schächte und Aufzüge gibt es seit [BIM-16](../BIM-16/Erschliessung.md) als Bauteile. Dieses Haus enthält sie nicht. Im Flur bleibt östlich des Treppenaustritts zwischen x 8,00 und 9,80 in allen Geschossen Platz dafür. Die Treppen bleiben gerade Läufe.

## Prüfblatt

Die Sollwerte stehen in [Pruefblatt.csv](Pruefblatt.csv). Sie wurden aus dem Entwurf von Hand gerechnet und festgelegt, bevor das Modell zum ersten Mal lief. Der Test liest diese Datei und vergleicht jeden Wert mit dem Modell. Ein Wert aus dem Programm wird nie zum Sollwert.

### Rechenwege

**Lichte Maße.** Von den Achsen gehen die halben Wanddicken ab. In x bleiben 10 − 2 × 0,18 = 9,64 m, in y 9 − 2 × 0,18 = 8,64 m. Im Norden bleiben bis Wand A 3,50 − 0,18 − 0,12 = 3,20 m. Der Flur misst 5,90 − 3,50 − 0,12 − 0,06 = 2,22 m. Im Süden bleiben 9,00 − 5,90 − 0,18 − 0,06 = 2,86 m.

**Gegenprobe der Räume.** 9,64 × 8,64 = 83,2896 m². Die Innenwände belegen 2,3136 + 1,1568 + 0,3840 + 0,3432 = 4,1976 m². Es bleiben 79,0920 m². Die fünf Räume ergeben 18,4320 + 12,0320 + 21,4008 + 10,7536 + 16,4736 = 79,0920 m².

**Treppe.** Die Geschosshöhe beträgt 2,73 + 0,33 = 3,06 m, geteilt durch 17 sind das 0,18 m. Für 2,10 m Durchgang dürfen drei Stufen unter der Decke liegen, denn 2,73 − 3 × 0,18 = 2,19 m und 2,73 − 4 × 0,18 = 2,01 m. Die Öffnung ist 4,32 − 3 × 0,27 = 3,51 m lang und mit 5 cm Rand je Seite 1,10 m breit.

**Dach.** Die Grundfläche ist (10,36 + 1,00) × (9,36 + 1,00) m. Mit cos 35° = 0,819152 ergibt sich die Dachfläche. Der Aufbau ist 41,5 cm dick, lotrecht also 0,415 / 0,819152 = 0,5066 m. Vom Wandrand bis zum First sind es waagrecht 4,68 m, mit tan 35° = 0,700208 also 3,2770 m Höhe. Beim Pultdach gilt cos 10° = 0,984808.

**Wände.** Volumen = (Achslänge × lichte Höhe − Öffnungen) × Gesamtdicke. Überschneidungen an den Ecken sind nicht abgezogen. Das entspricht der Regel im Umbauregister.

**Streifenfundamente.** Die Streifen stoßen an den Ecken stumpf aneinander. Im Keller laufen die nördlichen und südlichen 10 + 0,65 = 10,65 m lang durch, die beiden anderen messen 9 − 0,65 = 8,35 m. Beim Anbau läuft der östliche 4 + 0,65 = 4,65 m durch. Die beiden anderen reichen von der Außenkante des Haupthauses bei x 10,18 bis x 13,675 und sind je 3,495 m lang.

**Geschossplatten.** PLAN führt den Umriss der Geschossplatte auf den Wandachsen, siehe „Kontur aus Wandachsen“ in den Geschosseinstellungen. Brutto sind das 10 × 9 = 90 m². Ohne die Treppenöffnung bleiben 90 − 3,861 = 86,139 m². Die Ergebnisse dürfen nicht als Außenmaß der Decke gelesen werden.

### Berichtigungen vor dem ersten Vergleich

Beide Punkte fielen beim Gegenlesen des Quelltexts auf. Zu diesem Zeitpunkt war das Modell noch nicht gelaufen. Die neuen Werte sind von Hand gerechnet.

| Kennung | Alt | Neu | Grund |
| --- | --- | --- | --- |
| M7 | 96,9696 m² | 90 m² | Falsche Bezugskante im Handansatz: Außenmaß 10,36 × 9,36 statt Achsmaß 10 × 9 |
| M8 | 93,1086 m² | 86,139 m² | Folge aus M7, die Treppenöffnung von 3,861 m² bleibt |
| A3, A4 | 10,36 m, 9,36 m | unverändert | Das Außenmaß ist richtig. Der Test hat es am Plattenumriss gemessen, jetzt an Achse und Dicke der Außenwände |
| U4 | 38,2344 m² | unverändert | Der Sollwert ist richtig, das Programm rechnete anders |

**Ursache bei U4.** Nach dem Teilabbruch stehen zwei Reste von Wand B frei im Raum. Die Raumerkennung gab in diesem Fall die Fläche bis zu den Wandachsen aus, also einen zu großen Wert, gekennzeichnet als „Achsfläche“. Jetzt führt die Raumkontur um freie Wandstücke herum, wenn sie an eine Raumwand anschließen. Der neue Test in `src/raeume.rs` prüft das mit eigenen Handwerten. Zwei Fälle bleiben bei der gekennzeichneten Achsfläche: eine Wand ohne jeden Anschluss im Raum und ein freies Ende, das im Körper einer anderen Wand steckt.

### Abgleich mit dem Dachstand vom 28. Dezember 2026

Der Stand mit Rinnen, Fallrohren, Dacheinbauten und Erschließung ändert kein Sollmaß. Grundlage ist der Vergleich des Quelltexts, das Modell ist auch danach noch nicht gelaufen.

| Kennung | Ergebnis |
| --- | --- |
| M1 bis M6 | Das Umbauregister rechnet Wände unverändert. Giebelfenster und geführte Innenwände gehen dort nicht ein, und dieses Haus hat keine. |
| M7, M8 | Umriss der Geschossplatte und Treppenöffnung unverändert. Neue Deckenöffnungen entstehen nur durch Schacht, Aufzug oder Rampe. |
| D1 bis D4, H6 | Dachflächen, Auflager und Dachaufbau unverändert. Der neue Abzug betrifft nur Gauben und Dacheinbauten. |

Rinnen und Fallrohre setzt PLAN nicht von selbst. Das Referenzwohnhaus hat deshalb keine.
