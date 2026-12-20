# CAD-08 · Einen Körper aus einem Profil bauen

Mit **Strg+K → Körper aus Profil** öffnest du das Werkzeug für das aktuelle Geschoss. Bei schmalem Fenster wechselst du zwischen **Ansicht** und **Maße**. Ein vorhandener Körper kann zu Beginn bereits ausgewählt sein. Über die Liste im Kopf wählst du den gewünschten Körper oder **Neuer Körper**.

## Terrasse mit Schacht

1. **Terrasse** legt im Entwurf eine Platte mit runder Öffnung, einem Kreisbogen, einer Splinekante und einer Nische an. Unter **Querschnitt** siehst du die Ausgangskontur.
2. Wähle **Extrusion**. Gib −80 mm für die Unterkante, 320 mm für die Höhe sowie 120 mm und 35 mm für den Versatz in X und Y ein. Die obere Kontur liegt dadurch seitlich versetzt.
3. Wechsle zwischen **3D** und **Schnitt**. Die orange Schnittlinie in 3D folgt der Schnitthöhe. Prüfe an einer zweiten Höhe, wo der Schacht verläuft. Der Nettoquerschnitt ist hier entlang der ganzen Höhe gleich.
4. Ändere die Höhe auf 360 mm. **Körper prüfen** zeigt das verwendete Profil, die Maße und den Abzug für die Öffnung. In diesem Schritt sind es 11,031650 m³ netto.
5. Mit **Korrigieren** gehst du zurück. **Körper übernehmen** fügt die Konstruktion dem Modell hinzu. **Strg+Z** nimmt die Übernahme einschließlich der neuen Beispielkontur zurück.

### Dieselbe Terrasse per Auftrag

Nach **Terrasse** öffnest du **Auftrag eingeben** oder im schmalen Fenster **Auftrag**. Wähle **Beispieltext → Auftrag prüfen** oder schreibe selbst.

> Extrusion Höhe 320 mm, Unterkante −80 mm, X 120 mm, Y 35 mm

Für frei formulierte Sätze kannst du bei eingerichtetem lokalen Modell **Freies Beispiel → Lokale KI beauftragen** wählen. Das Modell ordnet die Zahlen des Texts zu. Der Geometriekern konstruiert daraus den Körper. Kontrolliere besonders den Unterschied zwischen Höhe und Unterkante sowie die Richtung des Versatzes. Du kannst einen laufenden Auftrag abbrechen.

**Bisher** und **Vorschlag** zeigen die beiden Formen. **Verwerfen** lässt den Entwurf unangetastet. Mit **In den Entwurf** kannst du jedes Maß ändern. Korrigiere auch hier 320 auf 360 mm. Der ursprüngliche Vorschlag und das verwendete Maß bleiben getrennt dokumentiert. Erst **Körper prüfen → Körper übernehmen** ändert das Projekt.

## Drehung und Profilführung

| Arbeit | Vorgehen | Darauf achten |
|---|---|---|
| Gebogene Sitzbank | **Sitzring → Drehung**. Lage der senkrechten Achse, Innenradius, Anfang und Drehwinkel ändern. | Der Innenradius beginnt am linken Rand des aufrecht gestellten Profils. Seine X-Richtung zeigt radial nach außen. Ein positiver Winkel läuft im Grundriss im Uhrzeigersinn. |
| Geschwungener Rand | **Gartenkante → Führung**. Querschnitt und offenen Leitweg wählen. | Der Weg liegt waagerecht. Bei einem Weg in Richtung +X verschiebt ein positiver Wert die Profilmitte nach −Y. |
| Eigene Form | In **Profile zeichnen** einen Außenrand schließen, bei Bedarf Öffnungen ergänzen und prüfen. Für die Führung einen zweiten offenen Linien- und Bogenzug zeichnen. | Querschnitt und Weg liegen im selben Geschoss. Der Weg braucht tangentiale Übergänge. An engen Innenradien darf sich das Profil nicht selbst schneiden. |

Für eine Drehung kannst du beispielsweise „Drehung Winkel 240°, Innenradius 1250 mm, Achse X 5400 mm, Achse Y 4200 mm, Start 25°, Unterkante 450 mm“ eingeben. Für einen Rand lautet ein Beispiel „Profilführung Versatz 120 mm, Unterkante 630 mm“.

## Einen Anschluss nachträglich ändern

Mehrere Körper können dieselbe Zeichnung verwenden. Öffne am Bauteil **Profil bearbeiten** oder wähle das Profil unter **Profile zeichnen**. Nach der Bearbeitung nennt **Änderung prüfen** die betroffenen Körper und die Änderungen der Mengen. Ein belegtes Profil lässt sich erst nach dem Lösen seiner Verknüpfungen entfernen. Die Vorgabe für die Unterkante neuer Körper hat keinen Einfluss auf bereits übernommene Körper.

Mit **Ausgabe …** kannst du auch einen Entwurf getrennt prüfen. CSV enthält die Mengen, SVG den horizontalen Schnitt, JSON die Ausgangsdaten und OBJ ein geschlossenes Dreiecksnetz in Metern. Im OBJ steht Y gegenüber dem Bildschirmgrundriss mit umgekehrtem Vorzeichen. Z enthält die Geschosshöhe. Die Feinheit des Netzes beeinflusst die Darstellung im Fremdprogramm. Das Projekt behält die ursprünglichen Kurven.

Die Beispiele prüfen einzelne Formen. Das Wohnhaus zeigt die Einbaulagen einschließlich des Untergeschosses, ohne eine abschließend modellierte Gründung, Geländeanbindung oder Tragwerksfreigabe. Die Körper haben derzeit keine automatische konstruktive Verbindung mit einer Decke oder Wand. Prüfe Überschneidungen und Anschlüsse gesondert.

[Prüfergebnisse](Pruefbericht.md) · [Zeichnen mit Kurven](../CAD-05/Profile.md)
