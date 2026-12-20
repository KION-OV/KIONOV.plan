# CAD-06 · Einen Anbau an einer schrägen Bestandskante zeichnen

**Strg+K → Profile zeichnen** öffnet den Grundriss des aktuellen Geschosses. Wähle **Neu** und **Linie**. Im kleinen Fenster wechselst du zwischen der Zeichnung und den Maßen. Für den ersten Versuch kannst du **Grundriss** ausschalten und nur mit den vier Punkten arbeiten.

## Vier Ecken von Hand

Am Ende entsteht ein Rechteck mit 4,25 m Länge, 2,80 m Tiefe und 17,5° Drehung. Die Unterkante liegt 1,12 m über dem Bezug des aktuellen Geschosses. Alle vier Punkte gehören zu einer Ebene.

1. Bewege den Zeiger auf die Zeichnung und drücke **M**. Wähle **X und Y**. Trage für X `200 mm`, für Y `3800 mm` und bei UK `112 cm` ein. Mit **Enter** oder **Setzen** entsteht der erste Punkt.
2. Drücke erneut **M**. Wähle **Länge / Winkel** und trage `4,25 m` und `17,5°` ein. Die Vorschau der schrägen Kante (`0.9.9-Lage-02/720-LaengeWinkel.png`, lokal) zeigt das Ziel vor dem Setzen. Lass UK leer, um dieselbe Höhe zu behalten.
3. Zeige auf den zweiten Endpunkt der soeben gezeichneten Kante. Mit **R** richtest du die lokale X-Achse an der Kante aus. Alternativ wähle **Bezug → Letzten Punkt festhalten**, gib bei der Richtung 17,5° ein und klicke **Ausrichten**. Prüfe, dass X′ in der Zeichnung tatsächlich bei 17,5° liegt. **M → Versatz** setzt die dritte Ecke bei ΔX `0` und ΔY `280 cm`. Ansicht mit den beiden Hilfsachsen (`0.9.9-Lage-02/720-Bezugsachse.png`, lokal)
4. Wähle **Bezug → Letzten Punkt festhalten**. Damit verschiebst du die gedrehte Achse zur dritten Ecke. Setze mit **M → Versatz** die letzte Ecke bei ΔX `−4250 mm` und ΔY `0`. Mit **Schließen** verbindest du sie mit der ersten Ecke. Im kleinen Fenster findest du die Funktion unter **Maße → Rand schließen**.
5. Kontrolliere die beiden Seitenlängen (`0.9.9-Lage-02/720-Lagepruefung.png`, lokal) und prüfe die Nettofläche von 11,90 m². **Profil übernehmen** schreibt den Entwurf in das Projekt. Die Höhe dient als Vorgabe für einen neuen [Körper aus Profil](../CAD-08/Profilkoerper.md). Die Unterkante bereits verknüpfter Körper bleibt erhalten.

X steigt im Plan nach rechts, Y nach unten, der Drehwinkel im Uhrzeigersinn. Längen ohne Einheit gelten als Millimeter. Bei der Winkeleingabe sind Grad, gon und rad möglich. Die angezeigten Werte sind gerundet. Bei einem neuen Punkt müssen beide Koordinaten beziehungsweise beide Maße eingetragen werden. Die grauen Hinweise geben nur die Lage des Zeigers an. **Esc** verwirft den angefangenen Eintrag einschließlich der noch offenen Höhe.

## Bestehende Geometrie nutzen

| Aufgabe | Handgriff |
|---|---|
| Anschluss an eine Wand oder ein anderes Profil | **Grundriss** und **Fang** einschalten. Auf Endpunkt, Kantenmitte, Kreismitte, Lotfuß oder Kreuzung zeigen. Kontrolliere die eingeblendete Quelle. |
| Mehrere Punkte liegen dicht beieinander | Zeiger ruhig halten und mit **Tab** die angebotenen Treffer durchgehen. Ein Pluszeichen zeigt eine begrenzte Trefferauswahl an. Für kleine Details näher heranzoomen. |
| Auf einen festen Punkt beziehen | Mit **F** den Bezug am Zeiger merken. **R** übernimmt zusätzlich die Tangente der gewählten Kante. Bei einer Kurve ist die genaue Fangstelle entscheidend. |
| Rechtwinklig weiterzeichnen | **Umschalt** halten. Bei gedrehtem Bezug gelten die beiden lokalen Achsen. Zum vorübergehend freien Setzen **Alt** halten. |
| Wieder von Punkt zu Punkt messen | **Bezug → Bezug lösen** wählen. Dann orientiert sich der nächste Versatz wieder am letzten Punkt. |

## Den Anbau per Maßauftrag anlegen

Wähle **Auftrag → Anbau**. Die beiden folgenden Aufträge führen zum selben Rechteck.

> Anbau 4,25 m × 280 cm ab X 200 mm Y 3800 mm bei 17,5 Grad UK 1120 mm

> Ampliamento 425 cm x 2,8 m da X 20 cm Y 3,8 m a 17,5° quota 1,12 m

Mit **Maßauftrag lesen** prüft die Anwendung den Text lokal und zeigt die Zuordnung der Maße (`0.9.9-Lage-02/1024-Lageauftrag.png`, lokal). Nach **Als Entwurf** kannst du den Vorschlag ändern. **Verwerfen** lässt die bisherige Zeichnung stehen. Prüfe vor der endgültigen Übernahme Lage, Drehung und Unterkante. Die feste Maßfolge braucht kein Sprachmodell. Freie Sprachaufträge stehen bei anderen Profilvorlagen und beim Erstellen von Profilkörpern zur Verfügung.

[Prüfergebnisse](Pruefbericht.md) · [Kurven und Öffnungen](../CAD-05/Profile.md) · Testprojekt (`0.9.9-Lage-02/Anbau.kplan`, lokal)
