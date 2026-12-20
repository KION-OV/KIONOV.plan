# In 3D hinter einer Wand arbeiten

**Zum Ausprobieren** im Startfenster **Wohnhaus mit Anbau** wählen, ins EG wechseln und **3D** öffnen. In der Modellansicht unten rechts **Schnittbox** wählen. Falls dort nur die CPU-Ansicht verfügbar ist, fehlt die aktive GPU-Ansicht für diese Werkzeuge.

![Schnitt über die Fenster im Erdgeschoss](0.9.9-Haus-03/1440-100-Schnittbox.png)

## Den Anbau untersuchen

1. **Nur Geschoss** wählen. Mit gedrückter Maustaste drehen und mit dem Rad zum Anbau rechts am Wohnhaus zoomen. **Gesamt** im Fenster *Schnittbox* setzt die Grenzen um das dargestellte Modell. Die linke Seite jeder Leiste gibt den Anfang, die rechte Seite das Ende des sichtbaren Bereichs an. Die Felder zeigen Meter in Projektachsen.
2. **Geschoss** legt die obere Grenze 1,35 m über den Fußboden. X, Y oder Z am Griff oder numerisch eingrenzen. **Aktiv** lässt die Einstellungen beim vorübergehenden Ausschalten stehen. **Auswahl** konzentriert die Ansicht auf das gewählte Element. Die Schnittbox lässt sich am Kopf verschieben und am Schließsymbol aus dem Weg räumen.
3. Die Außenwand am Anbau **#122** auswählen. Unter **Sichtbarkeit** auf **Transparent** gehen. Ein Klick trifft nun das nächste sichtbare Bauteil. **Ausblenden** nimmt die Wand ganz aus dem Blick. Für die Tür **#127** aus Richtung der Stirnseite leicht schräg durch den Anbau schauen. Die genaue Blickrichtung entscheidet, ob Wand, Glas oder Tür getroffen wird.
4. Zum **Grundriss** wechseln. Türnummer, Geschoss und Eigenschaften gehören zum gewählten Einbau. **Wieder zeigen** stellt die ausgeblendete Referenz wieder dar, **Alles zurück** setzt auch Grenzen, Kanten und Schattierung zurück.

![Tür hinter dem ausgeblendeten Bauteil](0.9.9-Haus-03/1280-TuerOffen.png)

Kamera, Sichtbereich und Transparenz verändern keine Wand, Menge oder Projektdatei. Pro Ansicht kann jeweils ein Bauteil im Hintergrund transparent oder ausgeblendet bleiben. In der explodierten Ansicht beziehen sich die Z-Werte auf die sichtbaren Abstände. Für Projektmaße **Kompakt** wählen.

## Was bereits präzise ist

Wandkörper erhalten an der Schnittebene eine Schnittfläche mit Schraffur. Der sichtbare Schnitt und die Auswahl verwenden dieselben Grenzen. Die Auswahl wird über die Tiefenprüfung auf der Grafikkarte ermittelt. Bauteile behalten ihre Kennung, wenn sich die sichtbare Detaillierung ändert. Für Maße gelten die Projektkoordinaten der ursprünglichen Bauteile.

Freie Profilkörper und andere freie Dreiecksnetze können vor einem Bauteil die Auswahl verdecken. Solche Netze werden grafisch angeschnitten. Eine geschlossene Schnittfläche und eine eigene Auswahlkennung für jedes freie Teil fehlen noch. Rahmen und Beschläge haben aktuell keine eigenen baulich unabhängigen Kennungen. Diese Grenzen betreffen die Anzeige. Eine physische Aussparung in der Konstruktion ist ein gesonderter Arbeitsvorgang.

[Zur Prüfung mit Wohnhaus, Büropark und Komplexmodell](Pruefbericht.md)
