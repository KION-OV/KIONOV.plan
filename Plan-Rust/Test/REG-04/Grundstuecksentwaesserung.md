# REG-04 · Grundstücksentwässerung

Stand 29. Dezember 2026. Umgesetzt und im gemeinsamen Testlauf bestanden. Die Fachabnahme steht aus.

Vorgänger: [Dachentwässerung](../REG-01/Dachentwaesserung.md), [Rückhaltung](../REG-02/Rueckhaltung.md), [Versickerung](../REG-03/Versickerung.md), Leitungen im Außenbereich (LAND-10) und [Oberflächenwasser](../LAND-11/Oberflaechenwasser.md).

## Umfang

Der Bereich „Dachentwässerung“ hat eine neue Seite „Grundstück“. Sie verfolgt das Regenwasser von jeder Quelle bis zu seinem Ziel.

- **Quellen.** Fallrohre, Rinnen, Mulden und Schächte im Gelände, Vordächer und Wintergärten mit Rinne, Balkone, Loggien und Terrassen mit Rinne oder Ablauf. Sie erscheinen von selbst.
- **Weg.** Die Leitungen und Schächte aus „Leitungen & Hausanschlüsse“. Es zählen Regen- und Mischwasser ohne stillgelegte Leitungen. Die Punkte einer Leitung stehen in Fließrichtung.
- **Ziele.** Rückhaltung, Versickerung oder ein benannter Anschluss, jeweils mit Quelle und Stand. Auch der Überlauf eines vollen Speichers bekommt ein Ziel.
- **Lageplan.** Er zeigt Senken mit Wasserfläche und Tiefe, die Überlaufstelle, den Weg des Überlaufs, Leitungen, Quellen und Leitungsenden. Ein Klick hebt den Weg hervor und zeigt die Rechnung dazu.
- **Mengen.** Abflusswirksame Fläche, Abfluss und Volumen je Quelle, Strecke und Ziel.

Das Ergebnis steht auch in `Regenwasser.txt`.

Übergabepunkte für Leitungen gibt es jetzt zusätzlich an Anlagen im Gelände, an Vorbauten mit Fallrohr und an Balkonen. Die Karte im Bereich „Grundstück“ zeigt die Freianlagen aus LAND-09, Bestand und Entfall gestrichelt.

## Rechnung

Es gibt keinen zweiten Rechenkern. Dachflächen kommen aus REG-01, Einzugsgebiete, Senken und Überläufe aus LAND-11, der Leitungsverlauf aus LAND-10. Neu sind nur die Summen entlang des Netzes. A ist die abflusswirksame Fläche in m², r die Regenspende in l/(s·ha), D die Regendauer in min.

| Größe | Rechnung |
|---|---|
| Fläche von Vorbau und Balkon | Grundfläche · Abflussbeiwert |
| Abfluss in l/s | (A + Fläche überlaufender Senken) · r / 10 000 |
| Volumen in m³ | A · r / 10 000 · D · 60 / 1000 + Überlaufvolumen |
| Strecke und Ziel | Summe aller Quellen, die dort ankommen |

Eine volle Senke zählt beim Abfluss mit ihrer ganzen Fläche. Beim Volumen fehlt, was in ihr stehen bleibt. Läuft sie nicht über, zählt sie nicht.

Jeder Schritt steht im gemeinsamen Rechenstand mit Eingaben, Einheiten, Quelle, Eingaberevision und Zwischenwerten. Fehlt eine Angabe, bleibt das Ergebnis ungeklärt und erscheint als offener Befund.

## Bedienung

Von Hand und über den KI-Agenten läuft derselbe Vorgang: Ziel setzen oder entfernen, Abflussbeiwert setzen oder entfernen, Fallrohre nach dem Leitungsnetz zuordnen. Jede Änderung zeigt zuerst eine Vorschau und ist ein Schritt im Verlauf.

Endet die Leitung eines Fallrohrs in der Versickerung, das Fallrohr ist dort aber nicht zugeordnet, meldet die Seite den Widerspruch. „Zuordnung der Fallrohre angleichen“ behebt ihn.

Rückhaltung und Versickerung zählen Vorbauten, Balkone und Anlagen im Gelände mit, wenn deren Weg dort endet.

## Abnahmefall

Die [Handrechnung](Handrechnung.md) entstand vor dem ersten Vergleich mit dem Programm. Das [Prüfgrundstück](Grundstueck.csv) ist frei erfunden.

| Größe | Sollwert |
|---|---:|
| Senke: Spiegel, Tiefe, Volumen | 99,90 m, 0,50 m, 0,952 m³ |
| Zulauf bei 200 l/(s·ha) über 60 min | 1,814 m³ |
| kontrollierter Überlauf in die Rinne | 0,862 m³ |
| AL-01 ab Rinne | 0,51 l/s, 0,884 m³ |
| AL-02 ab Balkon | 0,09 l/s, 0,324 m³ |
| AL-03 bis zum Anschluss | 0,60 l/s, 1,208 m³ |
| AL-03 bei 300 l/(s·ha) über 10 min, ohne Überlauf | 0,144 l/s, 0,086 m³ |

## Grenzfälle

| Fall | Verhalten |
|---|---|
| Kein Anschluss, keine Versickerung, keine Rückhaltung | AL-03 führt weiter 0,60 l/s und 1,208 m³. Beides steht als „Ohne Ziel“ in der Übersicht, im Lageplan und in den Befunden. |
| Regenspende oder Abflussbeiwert fehlt | Abfluss und Volumen sind ungeklärt, auch für alle folgenden Strecken. |
| Mehrere Abgänge an einem Schacht | Offen. Die Aufteilung ist nicht bekannt. |
| Leitungen im Kreis oder gegen die Fließrichtung | Offen, mit Kennung der Stelle. |
| Senke läuft in eine Öffnung am Haus oder an keine Anlage | Warnung mit Menge und Ort. |
| Anlage im Gelände nennt eine andere Art von Ziel als ihre Leitung, etwa Versickerung statt Anschluss | Warnung. Zwei verschieden benannte Anschlüsse meldet die Prüfung nicht. |
| Vorbau mit Tropfkante, Balkon mit freier Kante | Hinweis. Das Wasser zählt zum Gelände. |

## Grenzen

- Keine Bemessung von Rohren, Rinnen oder Schächten. Fließzeit, Rückstau und Gefälle der Leitung kommen nicht vor. Kein Nachweis nach einer Norm.
- Ein Regenereignis: die Regenspende der Dachentwässerung. Rückhaltung und Versickerung rechnen weiter mit ihrer eigenen Regenreihe.
- Rückhaltung und Versickerung zählen die Fläche vor einer Anlage ohne das Wasser aus vollen Senken. Ein Hinweis nennt den Fall.
- Flächen unter Vordach, Wintergarten und Balkon zieht das Geländemodell nicht ab. Dort kommt etwas zu viel Wasser an.
- Am Balkon gibt es keine genaue Lage für den Ablauf. Die Leitung beginnt in der Mitte der tiefen Kante oder des Balkons.
- **Tiefgarage und Hof (BIM-42):** Die Garage hat keine Angaben zu Abläufen oder Hofentwässerung. Angebunden ist deshalb nichts. Eine Hoffläche lässt sich als Fläche und Rinne im Gelände führen.
- **Überlaufziel in LAND-11:** Grenzen an einer Überlaufstelle mehrere tiefere Richtungen an, entscheidet die Reihenfolge der Geländepunkte und nicht das stärkste Gefälle. Im Abnahmefall liegt die Rinne genau an der Überlaufstelle, das Ziel ist dort eindeutig.

## Offener Prüfstand

- Im gemeinsamen Testlauf vom 29. Dezember 2026 bestehen alle Tests zu diesem Paket. Die Werte des Programms stimmen dort mit der Handrechnung überein.
- Vier Prüfbilder sind aufgenommen und angesehen: Überlauf der Senke, Strecke mit Rechenweg, Leitungsende ohne Ziel, Ziel eintragen.
- Eine Abnahme am laufenden Programm steht aus.
- Die unabhängige fachliche Gegenprobe aus der Roadmap steht aus.
