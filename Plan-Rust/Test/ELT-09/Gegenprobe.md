# ELT-09 · Prüfblatt für die Gegenprobe

Für eine Elektrofachkraft. Ziel ist die Frage, ob Schema, Kennzeichen und Klemmenliste einer Anlage aus dem Programm fachlich richtig sind. Dieses Blatt ist nicht ausgefüllt. Bis dahin gilt der Stromlaufplan als Planungsunterlage ohne fachliche Freigabe.

**Unterlagen:** `Stromlaufplan.pdf`, `Klemmenliste.csv` und `Betriebsmittel.csv` aus dem Projektpaket, dazu der [Bericht](Stromlaufplan.md). Für jede Netzform genügt ein Verteiler mit einem nachgeordneten Verteiler.

| Angabe | Eintrag |
|---|---|
| Geprüfter Programmstand | |
| Geprüfte Anlage oder geprüfter Beispielfall | |
| Name und Qualifikation | |
| Datum | |

Ergebnis je Zeile: **richtig**, **falsch** mit Begründung oder **nicht geprüft**.

## 1. Regeln, die das Programm anwendet

Diese Regeln erzeugen Leiter oder rote Widersprüche. Sie stützen sich auf öffentliche Sekundärquellen, die Normen selbst lagen nicht vor.

| Nr. | Regel | Ergebnis |
|---|---|---|
| 1.1 | Bei TN-C und TN-C-S führt die Zuleitung L1, L2, L3 und PEN, bei TN-S L1, L2, L3, N und PE. | |
| 1.2 | Am Netzanschluss führt die Zuleitung bei TT L1, L2, L3 und N. Der PE kommt vom Anlagenerder. | |
| 1.3 | Am Netzanschluss führt die Zuleitung bei IT L1, L2 und L3. Ein mitgeführter N ist zulässig, der PE kommt vom Anlagenerder. | |
| 1.4 | Hinter TN-C-S und TN-S gilt ohne eigene Angabe TN-S. Hinter TT gilt TT, hinter IT gilt IT. | |
| 1.5 | Hinter TN-C muss jemand festlegen, ob der PEN weitergeführt oder aufgeteilt wird. | |
| 1.6 | Nach der Aufteilung ist ein PEN in nachgeordneten Verteilern ein Widerspruch. | |
| 1.7 | Ein Fehlerstrom-Schutzgerät in einem Verteiler mit PEN-Schiene (TN-C) ist ein Widerspruch. | |
| 1.8 | Überspannungsschutz: 3+0 passt nur zu TN-C und vor der Aufteilung bei TN-C-S. | |
| 1.9 | Überspannungsschutz: 4+0 und 3+1 passen zu TN-S und nach der Aufteilung bei TN-C-S. | |
| 1.10 | Überspannungsschutz: Bei TT ist nur 3+1 zulässig. Bei IT trifft das Programm keine Aussage. | |

## 2. Darstellung im Schema

| Nr. | Prüfpunkt | Ergebnis |
|---|---|---|
| 2.1 | Reihenfolge der Einspeisung: Schutzorgan, Zähler, Leitung, Schienen. Passt sie zum Aufbau der Anlage? | |
| 2.2 | Brücke zwischen N und PE steht nur im Verteiler mit der Aufteilung. | |
| 2.3 | Der PEN geht zuerst an die PE-Schiene. | |
| 2.4 | Der Überspannungsschutz ist in der gewählten Schaltung richtig verbunden. | |
| 2.5 | N der Stromkreise hinter einem Fehlerstrom-Schutzgerät kommt von diesem Gerät. | |
| 2.6 | Schaltzeichen für Leitungsschutzschalter, Fehlerstrom-Schutzgerät, Zähler, Ableiter und Klemme sind verständlich und richtig. | |

## 3. Kennzeichen

Die Kennbuchstaben sind mit öffentlichen Auszügen zu IEC 81346-2 abgeglichen.

| Nr. | Kennzeichen | Ergebnis |
|---|---|---|
| 3.1 | `FC` für Leitungsschutzschalter und Sicherung, `FB` für Fehlerstrom-Schutzgerät | |
| 3.2 | `FA` für Überspannungsschutz, `PG` für Zähler | |
| 3.3 | `XD` für Klemmen, `WD` für Leitungen | |
| 3.4 | Klemmen für PE und PEN liegen mit auf der Leiste `XD`. Nach den Auszügen gibt es für Schutzleiterklemmen die eigene Klasse `XE`. Ist die gemeinsame Leiste annehmbar? | |
| 3.5 | Leistungsschalter als Zuleitungsschutz heißen im Programm ebenfalls `FC`. Ist das annehmbar? | |
| 3.6 | Nummern: Stromkreis E-03 ergibt `-FC03`, die Zuleitung zu Verteiler 2 ergibt `-FC1002`. | |

## 4. Klemmenliste

| Nr. | Prüfpunkt | Ergebnis |
|---|---|---|
| 4.1 | Jeder Leiter jeder Leitung steht genau einmal je Ende. | |
| 4.2 | Anschluss innen und Ziel stimmen mit dem Schema überein. | |
| 4.3 | Die Aufteilung reicht für die Verdrahtung. Es fehlen Brücken und Querverweise zwischen Blättern. | |

## 5. Vom Programm nicht geprüft

Diese Punkte prüft die Fachkraft an der Planung selbst. Das Programm meldet dazu nichts.

- Mindestquerschnitte für PEN, N und PE
- Bemessung, Selektivität und Kurzschlussfestigkeit der Zuleitungen
- Erdungsanlage und Schutzpotentialausgleich
- Typ, Schutzpegel, Vorsicherung und Leitungslängen des Überspannungsschutzes
- Vorgaben des Netzbetreibers an Zählerplatz und Hauptleitung
- Isolationsüberwachung im IT-System

## Ergebnis

| Frage | Eintrag |
|---|---|
| Fehler, die vor einer Nutzung behoben sein müssen | |
| Hinweise ohne Einfluss auf die Nutzung | |
| Unterschrift | |
