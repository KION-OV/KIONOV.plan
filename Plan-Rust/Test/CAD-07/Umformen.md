# Umformen · Wände, Öffnungen und freie Konturen

**Erster Versuch** · Das Wohnhaus vor der Bearbeitung (`0.9.9-Anbau-02/Anbau-Ausgang.kplan`, lokal) als Kopie öffnen. Im EG **Strg+K → Umformen** aufrufen. Ohne Vorauswahl öffnet sich die Bauteilliste. Im Beispiel **Wände im Anbau** wählen und mit **Weiter** bestätigen. Vier Wände und vier zugehörige Öffnungen werden als Gruppe bearbeitet.

## Eine Kopie spiegeln

Im Zeichenbereich die Achse durch Klick und Ziehen festlegen oder unter **Spiegeln** die Lage direkt eingeben. Die Felder zeigen Millimeter und Grad an. Für den Prüfstand liegt ein Achspunkt bei X 18.000 mm, Y 4.250 mm. Der Winkel beträgt 87°. **Als Kopie anlegen** erhält den vorhandenen Anbau.

![Achsrichtung und Vorschau](0.9.9-Anbau-02/1440-100-Spiegelachse.png)

Mit **Auftrag eingeben** läuft derselbe Vorgang aus Text. In einem schmalen Fenster heißt der Knopf **Auftrag**. **Beispieltext** setzt einen eindeutigen Maßauftrag ein, **Auftrag prüfen** verarbeitet ihn direkt. Eine zweite Eingabe ist über **Freies Beispiel → Lokale KI beauftragen** möglich. Das lokale Modell bekommt den Text und die daraus gelesenen Maßangaben. Es weist den Maßfeldern ihre Nummern zu. Die Zeichnung und die Bauteilkennungen bleiben im CAD-Kern. Mit **Diktieren** lässt sich bei verfügbarer lokaler Spracherkennung ein Text einsetzen und kontrollieren.

1. **Bisher** und **Vorschlag** vergleichen. **Verwerfen** kehrt zum Auftrag zurück. Die Originaldaten bleiben erhalten.
2. **In den Entwurf** übernimmt erst die Eingabewerte. Den Winkel auf **83,5°** korrigieren.
3. **Änderung prüfen** zeigt den ursprünglichen Auftrag, die korrigierte Achse, die neuen Kennungen und die Zuordnung der Öffnungen. **Korrigieren** führt zurück zur Zeichnung.
4. **Änderung übernehmen** erstellt alle acht neuen Objekte in einem Schritt. **Strg+Z** nimmt die gesamte Änderung zurück. Über **Datei → Änderungsverlauf** lassen sich die beteiligten Bauteile nachvollziehen.

Das Spiegeln erhält die Wandseiten und den Bandpunkt. Beim gespiegelten Türblatt wechselt die Anschlagrichtung. Schichttypen, örtliche Abweichungen und Leibungsmaße folgen der Kopie. Messquellen und Bindungen des Originals werden keiner neuen Messung gleichgesetzt. Gegenstand der Probe ist eine geometrische Kopie. Tragwirkung, Lage auf dem Grundstück, neue Decken, Dächer, technische Trassen und Raumbezeichnungen sind separat zu prüfen.

## Eine Wand teilen und den Anbau verbreitern

- **Teilen** misst ab dem markierten Anfang A. An der sechs Meter langen Wand #122 würde ein Drittel durch Fenster #125 schneiden. Das Werkzeug erklärt den Konflikt. Bei **500 mm** bleibt die erste Teilstrecke #122. Das Fenster geht auf das zweite Wandstück über und behält seine Kennung.
- **Verlängern** verschiebt das gewählte Ende. Bei negativem Maß wird gekürzt. Im Beispiel wandert Ende B um 450 mm. Bei aktivierter Anschlussfolge gehen das angrenzende Wandende und seine Öffnung mit.
- **Strecken** verschiebt die Endpunkte im aufgezogenen Rahmen. Ecken verändern den Rahmen. Ziehen innerhalb des Rahmens legt den Versatz fest. Das Prüfbeispiel verschiebt die Stirnseite 650 mm. Eine nur teilweise eingeschlossene Öffnung wird abgewiesen.
- **Drehen** verwendet den angeklickten Drehpunkt, einen Winkel und optional eine Kopie. Das Rad zoomt, Umschalt und Ziehen verschiebt die Ansicht. **Alt** setzt den Punkt ohne Fang.

![Der Rahmen bestimmt die betroffenen Endpunkte](0.9.9-Anbau-02/720-Streckrahmen.png)

Bei einem angepassten Wandzug berücksichtigt das Werkzeug die unmittelbar anliegenden Wandenden. Die Prüfung kontrolliert die betroffenen Öffnungen und vorhandenen Bindungen. Eine Teilung mit einer noch gebundenen betroffenen Achse erfordert zuerst die Klärung ihrer Bezugspunkte. Weiter entfernte Bauteile, Netze und Platten werden nicht automatisch neu konstruiert.

## Abrunden, nach Weglänge teilen und den Profilkörper aktualisieren

Unter **Strg+K → Körper aus Profil** das Beispiel **Terrasse** prüfen und übernehmen. Im Profilwerkzeug die Terrassenkontur aufrufen.

1. Am Außenrand die erste Linie wählen. **Kante bearbeiten → Ecke runden** verbindet ihr Ende und die folgende gerade Kante tangential. Im Beispiel zunächst 350 mm eingeben, im Entwurf auf 420 mm korrigieren. Alternativ unter **Auftrag** den Satz „Ecke runden Radius 350 mm“ oder „Raccorda raggio 35 cm“ mit **Maßauftrag lesen** übernehmen.
2. Die Skizze zeigt Bogen, Mittelpunkt und Tangenten. **Im Entwurf anwenden** ändert zunächst nur die Kontur im Werkzeug. **Änderung prüfen** nennt auch den Volumenunterschied jedes verknüpften Bauteils. Anschließend die Änderung am Profil übernehmen.
3. Auf der kubischen Kante **Nach Länge teilen** wählen und 820 mm ab Anfang eingeben. Der Abstand folgt der Kurve. Über den Befehl „Kante teilen bei 82 cm“ lässt sich derselbe Punkt festlegen.

![Entwurf der Rundung an der Terrasse](0.9.9-Anbau-02/1280-Eckradius.png)

Die weiteren Werkzeuge drehen oder spiegeln das ganze Profil mit seinen Löchern um einen gewählten Bezug. **Ende strecken** ändert einen Knoten per ΔX und ΔY. Eine gemeinsame Ecke nimmt ihre Nachbarkante mit. Die Rundung unterstützt zwei aufeinanderfolgende gerade Kanten eines Profils. Bauteilwände mit gekrümmter Achse sind ein eigener Arbeitsschritt.

[Prüfergebnisse, Ausgangsdateien und bekannte Grenzen](Pruefbericht.md)
