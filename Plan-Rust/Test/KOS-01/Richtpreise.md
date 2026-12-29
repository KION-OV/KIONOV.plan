# KOS-01 · Südtiroler Richtpreisverzeichnis als Preiskatalog

Stand 28. Dezember 2026 · Paket KOS-01

**Prüfstand:** Im gemeinsamen Testlauf vom 29. Dezember 2026 bestehen alle Tests zu diesem Paket. Sie verwenden erfundene Preise. Am selben Tag hat PLAN unter Windows auch die amtlichen Dateien der Ausgabe 2026 gelesen. Anzahl der Positionen, Kapitel, Einheiten und fehlenden Preise stimmen mit der getrennten Auswertung unten überein.

## Umfang

| Teil | Inhalt |
| --- | --- |
| [Leser](../../src/richtpreise/einlesen.rs) | Beide XML-Dateien des Landes, gepackt oder entpackt, Deutsch und Italienisch gegeneinander geprüft |
| [Katalog](../../src/richtpreise/katalog.rs) | Kodex, fünf Ebenen mit vollem Text in beiden Sprachen, Einheit, Preis, Nettopreis, Spesen, Gewinn, Lohn und Lohnanteil, Sicherheit, Umweltkriterien |
| [Ablage](../../src/richtpreise/ablage.rs) | Eine Datei je Ausgabe im Datenordner des Benutzerkontos, mit Prüfsumme |
| [Suche](../../src/richtpreise/suche.rs) | Text, Kodex, Kapitel, Einheit, passend zu einer Menge, nur mit Preis, nur mit Umweltkriterien |
| [Zuordnung](../../src/richtpreise/bezug.rs) | Position ohne Jahrespräfix, übersteht den Wechsel der Ausgabe |
| [Projekt](../../src/richtpreise/projekt.rs) | Ausgabe, Preisstand und Prüfsumme des Kataloginhalts |
| [Fenster](../../src/richtpreise/fenster.rs) | Suchen, Text lesen, Ausgabe festlegen, neue Ausgabe laden, Position für ein anderes Fach wählen |

Das Repository enthält den amtlichen Katalog nicht. Die Tests verwenden einen [erfundenen Prüfkatalog](../../src/richtpreise/probe.rs) mit zwölf Positionen und dem Präfix `TST26_`.

## Quelle und Lizenz

Autonome Provinz Bozen – Südtirol, Richtpreisverzeichnis 2026, Lizenz CC BY 3.0, [Seite des Landes](https://contratti-pubblici.provincia.bz.it/de/informationssystem-offentliche-vertraege/richtpreisverzeichnis-2026). Das Fenster nennt Herausgeber, Ausgabe, Lizenz und die Umwandlung. Dateien ohne Vermerk „CC BY“ werden abgelehnt. Amtliche Texte und Kodexe bleiben unverändert, nur Leerraum am Rand eines Textes entfällt.

Die Ausgabe 2026 gilt ab 30. Juni 2026 (Beschluss der Landesregierung Nr. 511 vom 26. Juni 2026, Amtsblatt Nr. 26) bis 31. Dezember 2026. Übergangsweise gilt sie bis 30. Juni 2027 für Projekte, die bis dahin genehmigt wurden. Das Fenster zeigt den Stand zum heutigen Tag.

## Was ein Preis bedeutet

- Der Richtpreis enthält 15 % allgemeine Spesen und 10 % Gewinn, keine Mehrwertsteuer.
- In den XML-Dateien steht `0.00`, wenn das Land noch keinen Preis veröffentlicht hat. PLAN führt das als „kein Preis“ und rechnet nie mit null.
- Positionen mit der Einheit `%` sind Zuschläge und nie ein Preis.
- Beträge liegen in Cent vor. Gerundet wird erst der Betrag der Menge.

Umgerechnet wird nur, was eindeutig ist: Volumen zu Fläche mit der Dicke, Quadratmeter je Zentimeter zu Fläche oder Volumen, Tonne zu Kilogramm, Kilometer zu Meter, Kubikdezimeter zu Kubikmeter oder mit der Dicke zu Fläche. Die amtliche Einheit `cm` meint je nach Position eine Länge oder eine Dicke und wird deshalb nicht umgerechnet.

## Handrechnung

| Position im Prüfkatalog | Menge | Rechnung | Sollwert |
| --- | --- | --- | ---: |
| 200,00 €/m³ | Wand 25 cm, je m² | 200,00 × 0,25 | 50,00 € |
| 1,25 € je m² und cm | Platte 16 cm, je m² | 1,25 × 16 | 20,00 € |
| 1,25 € je m² und cm | je m³ | 1,25 × 100 | 125,00 € |
| 1.500,00 €/t | je kg | 1.500,00 ÷ 1.000 | 1,50 € |

## Auswertung der Ausgabe 2026

Verglichen wurden die XML-Dateien beider Sprachen untereinander und mit den CSV-Dateien des Landes.

| Prüfung | Ergebnis |
| --- | --- |
| Positionen | 21.681 je Sprache, alle Kodexe eindeutig, 41 Kapitel, 26 Einheiten |
| Ohne Preis | 5.520 Positionen |
| Deutsch gegen Italienisch | gleiche Reihenfolge, gleiche Preise und Analysewerte |
| XML gegen CSV | Kodex, Preis, Einheit, Umweltkriterien und alle Textebenen stimmen überein, ohne Leerraum und Anführungszeichen verglichen. Leere Felder und Nullen sind teils verschieden geschrieben |
| Prozent | 26 Positionen, davon 7 mit Wert |

Die Aufpreise für Bäume unter 01.04.14.09.A bis D stehen im Verzeichnis mit 375,71 bis 751,41 %. Das wirkt wie eine falsche Einheit in der Quelle. PLAN zeigt die Angabe unverändert und rechnet nicht damit.

Für Positionen ohne Preis lässt das Rundschreiben Nr. 2 der AOV vom 9. Juli 2026 vorläufig den Preis der Ausgabe 2025/1 mit einem Zuschlag von 1,75 % im Hochbau oder 1,14 % bei Infrastrukturen zu. Ist die Vorausgabe geladen, rechnet PLAN seit [KOS-04](../KOS-04/Bericht.md) im Hochbau damit und nennt Ausgabe und Zuschlag am Preis.

## Projekt und Wechsel der Ausgabe

Mehrere Ausgaben liegen nebeneinander auf dem Rechner. Ein Projekt bleibt bei der festgelegten Ausgabe, auch wenn eine neuere geladen ist. Fehlt sie auf einem Rechner oder hat sie dort einen anderen Inhalt, nennt PLAN das Problem und den nächsten Schritt. Festlegen und Aufheben laufen von Hand und durch den KI-Agenten über denselben Auftrag und sind je ein Schritt im Verlauf. Ältere Projekte bleiben unverändert lesbar.

Zuordnungen speichern den Kodex ohne Präfix und ein Merkmal des Textes in beiden Sprachen. In einer neuen Ausgabe meldet PLAN geänderten Text, geänderte Einheit oder eine entfallene Position. Bei geänderter Einheit wird nicht weitergerechnet.

## Schnittstelle für andere Fächer

```rust
let stand = book.richtpreise.stand();              // Katalog des Projekts oder Hinweis
let k = stand.katalog();                           // Option<&Arc<Katalog>>
k.position("02.04.68.01.A");                       // Position nach Kodex
k.suche(&Frage { text, fuer, ..Default::default() });
k.preis(&position, Einheit::Quadratmeter, dicke);  // Preis oder verständlicher Grund
k.bezug(&position);  k.aufloesen(&bezug);          // Zuordnung im Projekt
plan.richtpreise.waehlen(Auswahl { zweck, titel, frage });
plan.richtpreise.antwort(&zweck);                  // Option<Bezug>, einmalig
```

`bestand::fassung()` steigt mit jedem geladenen Katalog. Wer Ergebnisse zwischenspeichert, rechnet bei einem neuen Wert noch einmal.

## Der Katalog beim ersten Start

Umgesetzt: Das leere Fenster erklärt den Weg in zwei Schritten. „Seite des Landes öffnen“ führt im Browser zu den Dateien, „Dateien wählen“ liest beide Archive ein. Für die Ausgabe 2026 vergleicht PLAN die Prüfsummen mit dem geprüften Stand. PLAN lädt nichts aus dem Netz.

Seit [KOS-04](../KOS-04/Bericht.md) liest PLAN auch Dateien ein, die im Ordner `Richtpreise` neben dem Programm liegen.

Zu entscheiden: Bequemer wäre eine Schaltfläche, die beide Dateien nach ausdrücklicher Zustimmung direkt beim Land lädt, mit Anzeige von Adresse, Größe und Lizenz. Leser und Prüfsummen sind dafür vorhanden. Eine Beilage im Installationspaket wäre nach der Lizenz mit Quellenangabe möglich, veraltet aber mit jeder Ausgabe.

## Offen

- Praxistest an einem echten Vorhaben. Die Prüfbilder `Richtpreise-Start`, `Richtpreise-Suche` und `Richtpreise-Auswahl` sind angesehen.
- Der Test `amtliche_ausgabe_2026` liest beide Archive in 9,0 s, während der Rechner nebenher ausgelastet war. Die Ablage belegt 2,2 MB und lädt in 0,28 s. Eine Suche dauert höchstens 8 ms. Der Test braucht den Ordner der Archive in `KIONOV_RICHTPREISE` und läuft deshalb nur auf Rechnern, auf denen sie liegen.
- Mit einer neuen Ausgabe sind das Datum im Amtsblatt, die Prüfsummen und die Adresse der Landesseite zu ergänzen. Ohne diese Angaben lässt sie sich trotzdem laden.
