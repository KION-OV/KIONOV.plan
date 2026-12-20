# Ein schräger Schacht durch zwei Decken

**Schnelleinstieg** · Eine Kopie des Wohnhauses mit Durchbruch (`0.9.9-Schacht-02/Durchbruch.kplan`, lokal) öffnen und über **Strg+K → Körper verschneiden** die Verknüpfung aufrufen. Das Übungsmodell ergänzt den Grundriss neben dem Anbau um zwei eigene Geschossdecken mit einem bestehenden Treppenloch. So lässt sich das Beispiel getrennt von den regulären Decken des Hauses prüfen. EG und 1. OG verwenden dieselben Höhen wie das Haus.

## Die Lage prüfen

1. **3D → Ergebnis** zeigt den Schnittkörper. Mit gedrückter Maustaste drehen. Mit Umschalt verschieben. Mit dem Rad an der Zeigerposition zoomen. **Alle Ziele** zeigt beide Geschosse zusammen, **Kante** zeigt den Körper der gemerkten Kante. Die markierte Messlinie bleibt als Hilfslinie durch den Körper sichtbar.
2. **Ausgangsform**, **Ergebnis** und **Werkzeug** wechseln zwischen Platten, Aussparungen und dem verdrängten Schachtvolumen. **Werkzeugspur** legt die Kontur in der eingestellten Schnitthöhe als transparente Orientierung über die Ansicht. Zum direkten Maßvergleich **Grundriss** öffnen.
3. Im **Grundriss** EG oder 1. OG auswählen und die Höhe in der Platte einstellen. **Mitte** springt in die halbe Plattendicke. Das kleine orange Rechteck wandert durch die geneigte Achse mit der Höhe. Das große Treppenloch bleibt unverändert.
4. **Schnitt** verläuft durch die Werkzeugachse. Der Schacht steigt von −0,60 m auf +3,93 m und verschiebt sich dabei um 1,20 m nach rechts und 0,50 m in Y-Richtung. Die Breite im schräg durch den Grundriss geführten Schnitt kann daher von der Breite entlang X abweichen.

## Eine Änderung vorbereiten

**Von Hand** · Im Grundriss **Werkzeug ziehen** einschalten und die Lage mit dem Zeiger anpassen. Alternativ X, Y, Z in Millimetern eingeben. Die drei Werte sind der Gesamtversatz gegenüber dem Quellprofil. Y wächst im Plan nach unten, Z nach oben. Den Höhenversatz und die Neigung der Extrusion getrennt betrachten.

**Über einen Auftrag** · Die Ziele und das Werkzeug auswählen. Über **Auftrag eingeben** einen kurzen Text formulieren oder diktieren. Bei wenig Platz zeigt **Maße** die Eigenschaften, **Ansicht** bringt die Zeichnung zurück. Für den direkten Weg **Beispieltext → Auftrag prüfen** verwenden.

> Schacht abziehen, X 240 mm, Y −80 mm, Z 0 mm

**Freies Beispiel → Lokale KI beauftragen** ordnet die drei Maße aus einem ausformulierten Auftrag den Achsen zu. Die Zuordnung wird gegen die ursprünglichen Zahlen geprüft. Modell und ausgewählte Körper bleiben lokal. Für ChatGPT muss vorher ein Modell unter **KI und Konto** bestätigt sein. **ChatGPT-Freigabe prüfen** zeigt den vollständigen Auftrag und die Anweisung. Erst **Einmal senden** übermittelt diese Auswahl. Der Text kann selbst vertrauliche Angaben enthalten. Prüfe ihn vor jedem Senden. Diese Freigabe erlaubt keine Modelländerung.

**Bisher** und **Vorschlag** vergleichen den aktuellen Entwurf mit dem Angebot. **Verwerfen** belässt den Entwurf wie er ist. Über **In den Entwurf** lässt sich X von 240 auf 320 mm ändern. Die Aussparungen wandern um 80 mm, ihr Volumen bleibt gleich. **Form prüfen** zeigt die tatsächlichen Änderungen beider Decken, die Korrektur und die Mengen. Erst **Form übernehmen** ändert das Haus. **Strg+Z** nimmt beide Durchbrüche gemeinsam zurück.

## Einen Bezug behalten

Im Feld **Kantenbezug** eine Oberkante am ersten Werkzeugrand auswählen und **In 3D zeigen** wählen. Über **Kante merken** behält die Verknüpfung die Flächenzuordnung. Eine spätere Änderung des Quellprofils führt den Bezug nach, solange dieselbe Kante eindeutig bleibt. Bei geänderter Topologie den alten Bezug kontrollieren, gegebenenfalls **Bezug lösen** und eine andere Kante wählen. **Verknüpfung lösen …** ist ein anderer Vorgang. Er stellt die einzelnen unverrechneten Körper nach Prüfung wieder her.

| Rechenwert | Ausgangslage des Beispiels | Nach Verbreiterung |
|---|---:|---:|
| Schachtquerschnitt | 1,20 × 0,80 m | 1,50 × 0,80 m |
| Nettofläche pro horizontalem Deckenschnitt | 65,80 m² | 65,56 m² |
| Aussparung in 260 mm EG-Decke | 0,2496 m³ | 0,3120 m³ |
| Aussparung in 220 mm OG-Decke | 0,2112 m³ | 0,2640 m³ |
| Material beider Platten | 31,5840 m³ | 31,4688 m³ |

## Eigene Formen und Ausgabe

Neue Profile unter **Profile zeichnen** als geschlossene Kontur anlegen. Aus jedem Profil unter **Körper aus Profil** eine Extrusion erstellen. Eine Decke als solche kennzeichnen. Unter **Körper verschneiden** Werkzeug, Zielkörper und Verfahren wählen. Für die Vereinigung ein Ziel verwenden. Für die Differenz und die Schnittmenge können bis zu 16 Ziele in einem Schritt geprüft werden.

**Ausgeben …** schreibt Mengen als CSV, Körper als OBJ, die gewählte horizontale Ergebnislage als SVG oder die vollständige Verknüpfung und Ergebnisgeometrie als JSON. Der Dialog kann einen ungeprüften Entwurf separat exportieren. Im IFC4-Haus stehen die übernommenen Platten mit den echten Aussparungen. Das Werkzeug erhält während der Verknüpfung keine zweite Mengenposition.

Die direkte Verschneidung unterstützt geschlossene geradlinige Profile mit Innenkonturen und senkrechte oder schiefe Extrusionen. Gekrümmte Mantelflächen, Rotationskörper, beliebige Ketten aus mehreren booleschen Operationen und nachträgliche Löcher in den regulären Geschossplatten haben eigene Anforderungen. Die geometrische Prüfung ersetzt weder Tragwerks- noch Durchbruchsfreigabe. [Prüfbericht](Pruefbericht.md) · [Profilkörper](../CAD-08/Profilkoerper.md)
