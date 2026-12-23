"""Erzeugt die beiden synthetischen BCF-Pakete für IFC-11.

Aufruf: python Erzeugen.py
Die Pakete entstehen unabhängig vom Programmcode und sind bei jedem Lauf
bytegleich. Sie enthalten keine Daten aus Projekten. Die Elemente mit dem
Präfix "pruef" stehen absichtlich außerhalb der Schemas. An ihnen zeigt sich,
ob unbekannte Inhalte beim Rückschreiben erhalten bleiben.
"""

import struct
import zipfile
import zlib
from pathlib import Path

ORT = Path(__file__).resolve().parent
XSI = 'xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"'
KOPF = '<?xml version="1.0" encoding="UTF-8"?>\n'
A = "11111111-1111-4111-8111-111111111111"
B = "22222222-2222-4222-8222-222222222222"
C = "33333333-3333-4333-8333-33333333333"
V = "44444444-4444-4444-8444-44444444444"
PROJEKT = "0PruefProjekt000000001"
GESCHOSS = "0PruefGeschoss00000001"
WAND = "0PruefWand000000000001"
TUER = "0PruefTuer000000000001"
FENSTER = "0PruefFenster000000001"
LEUCHTE = "0PruefLeuchte000000001"
ABLAGE = (
    '<pruef:Ablage xmlns:pruef="urn:beispiel:pruefung" stufe="2">'
    "Fach <pruef:Nr>7</pruef:Nr> <![CDATA[a < b & c]]></pruef:Ablage>"
)


def png():
    """Bild mit 2 x 2 Punkten."""

    def teil(art, daten):
        summe = zlib.crc32(art + daten)
        return struct.pack(">I", len(daten)) + art + daten + struct.pack(">I", summe)

    zeile = b"\x00" + bytes([0, 120, 140, 247, 248, 250])
    kopf = struct.pack(">IIBBBBB", 2, 2, 8, 2, 0, 0, 0)
    return (
        b"\x89PNG\r\n\x1a\n"
        + teil(b"IHDR", kopf)
        + teil(b"IDAT", zlib.compress(zeile * 2, 9))
        + teil(b"IEND", b"")
    )


def punkt(name, x, y, z):
    return f"<{name}><X>{x}</X><Y>{y}</Y><Z>{z}</Z></{name}>"


def seiten(v30):
    return "<AspectRatio>1.5</AspectRatio>" if v30 else ""


def blick_auswahl(v30):
    """Parallel nach Norden, 45 Grad nach unten, 8 m Bildhöhe."""
    kamera = (
        "<OrthogonalCamera>"
        + punkt("CameraViewPoint", 4, -10, 10)
        + punkt("CameraDirection", 0, 1, -1)
        + punkt("CameraUpVector", 0, 1, 1)
        + f"<ViewToWorldScale>8</ViewToWorldScale>{seiten(v30)}</OrthogonalCamera>"
    )
    return f"""{KOPF}<VisualizationInfo Guid="{V}1" {XSI} xsi:noNamespaceSchemaLocation="visinfo.xsd">
  <Components>
    <Selection>
      <Component IfcGuid="{WAND}"/>
      <Component IfcGuid="{TUER}"><OriginatingSystem>Prüfprogramm</OriginatingSystem><AuthoringToolId>T-7</AuthoringToolId></Component>
    </Selection>
    <Visibility DefaultVisibility="true"/>
  </Components>
  {kamera}
  <pruef:Schatten xmlns:pruef="urn:beispiel:pruefung" an="ja"/>
</VisualizationInfo>
"""


def blick_schnitt(v30):
    """Perspektive senkrecht von oben, dazu Schnitt, Farbe und Ausnahmen."""
    kamera = (
        "<PerspectiveCamera>"
        + punkt("CameraViewPoint", 0, 0, 10)
        + punkt("CameraDirection", 0, 0, -1)
        + punkt("CameraUpVector", 0, 1, 0)
        + f"<FieldOfView>60</FieldOfView>{seiten(v30)}</PerspectiveCamera>"
    )
    farbe = f'<Component IfcGuid="{FENSTER}"/>'
    if v30:
        farbe = f"<Components>{farbe}</Components>"
    ebene = punkt("Location", 0, 0, 3) + punkt("Direction", 0, 0, 1)
    return f"""{KOPF}<VisualizationInfo Guid="{V}2">
  <Components>
    <Selection><Component IfcGuid="{FENSTER}"/></Selection>
    <Visibility DefaultVisibility="true"><Exceptions><Component IfcGuid="{LEUCHTE}"/></Exceptions></Visibility>
    <Coloring><Color Color="FF00788C">{farbe}</Color></Coloring>
  </Components>
  {kamera}
  <ClippingPlanes><ClippingPlane>{ebene}</ClippingPlane></ClippingPlanes>
</VisualizationInfo>
"""


def datei(v30):
    extern = "IsExternal" if v30 else "isExternal"
    return (
        f'<File IfcProject="{PROJEKT}" IfcSpatialStructureElement="{GESCHOSS}" {extern}="true">'
        "<Filename>Pruefhaus.ifc</Filename><Date>2026-12-01T08:00:00Z</Date></File>"
    )


def kommentar(nr, text, blick=""):
    verweis = f'<Viewpoint Guid="{blick}"/>' if blick else ""
    return (
        f'<Comment Guid="{C}{nr}"><Date>2026-12-0{nr}T09:05:00Z</Date>'
        f"<Author>pruefung@example.org</Author><Comment>{text}</Comment>{verweis}</Comment>"
    )


def zweites(status):
    return (
        f'{KOPF}<Markup><Topic Guid="{B}" TopicType="Request" TopicStatus="{status}">'
        "<Title>Ohne Blickpunkt</Title><CreationDate>2026-12-03T09:00:00Z</CreationDate>"
        "<CreationAuthor>pruefung@example.org</CreationAuthor></Topic></Markup>\n"
    )


def fassung_21():
    markup = f"""{KOPF}<!-- Synthetisches Prüfpaket -->
<Markup {XSI} xsi:noNamespaceSchemaLocation="markup.xsd">
  <Header>
    {datei(False)}
  </Header>
  <Topic Guid="{A}" TopicType="Clash" TopicStatus="Open" pruef:Rang="3" xmlns:pruef="urn:beispiel:pruefung">
    <ReferenceLink>https://example.org/aufgabe?a=1&amp;b=2</ReferenceLink>
    <Title>Türlaibung &amp; Wand abstimmen</Title>
    <Priority>Hoch</Priority>
    <Labels>Rohbau</Labels>
    <Labels>Ausbau</Labels>
    <CreationDate>2026-12-01T09:00:00+01:00</CreationDate>
    <CreationAuthor>pruefung@example.org</CreationAuthor>
    <Description>Die Öffnung liegt 5 cm zu nah an der Ecke.</Description>
    {ABLAGE}
  </Topic>
  {kommentar(1, "Bitte prüfen.", V + "1")}
  {kommentar(2, "Zweite Zeile" + chr(10) + "folgt hier.")}
  <Viewpoints Guid="{V}1"><Viewpoint>viewpoint.bcfv</Viewpoint><Snapshot>snapshot.png</Snapshot></Viewpoints>
  <Viewpoints Guid="{V}2"><Viewpoint>Schnitt.bcfv</Viewpoint></Viewpoints>
  <pruef:Anhang xmlns:pruef="urn:beispiel:pruefung"/>
</Markup>
"""
    version = (
        f'{KOPF}<Version VersionId="2.1"><DetailedVersion>2.1</DetailedVersion></Version>\n'
    )
    projekt = (
        f'{KOPF}<ProjectExtension><Project ProjectId="P-1"><Name>Prüfhaus</Name></Project>'
        "<ExtensionSchema></ExtensionSchema></ProjectExtension>\n"
    )
    return [
        ("bcf.version", version),
        ("project.bcfp", projekt),
        (f"{A}/", None),
        (f"{A}/markup.bcf", markup),
        (f"{A}/viewpoint.bcfv", blick_auswahl(False)),
        (f"{A}/Schnitt.bcfv", blick_schnitt(False)),
        (f"{A}/snapshot.png", png()),
        (f"{B}/markup.bcf", zweites("Active")),
        ("Zusatz/Protokoll.txt", "Unbekannte Datei, bleibt erhalten.\r\n"),
    ]


def fassung_30():
    markup = f"""{KOPF}<Markup>
  <Header>
    <Files>
      {datei(True)}
    </Files>
  </Header>
  <Topic Guid="{A}" ServerAssignedId="PH-12" TopicType="Issue" TopicStatus="Offen">
    <ReferenceLinks><ReferenceLink>https://example.org/aufgabe?a=1&amp;b=2</ReferenceLink></ReferenceLinks>
    <Title>Türlaibung &amp; Wand abstimmen</Title>
    <Labels><Label>Rohbau</Label></Labels>
    <CreationDate>2026-12-01T09:00:00Z</CreationDate>
    <CreationAuthor>pruefung@example.org</CreationAuthor>
    <Description>Die Öffnung liegt 5 cm zu nah an der Ecke.</Description>
    <Comments>
      {kommentar(1, "Bitte prüfen.", V + "1")}
      {kommentar(2, "Zweite Zeile" + chr(10) + "folgt hier.")}
    </Comments>
    <Viewpoints>
      <ViewPoint Guid="{V}1"><Viewpoint>viewpoint.bcfv</Viewpoint><Snapshot>snapshot.png</Snapshot></ViewPoint>
      <ViewPoint Guid="{V}2"><Viewpoint>Schnitt.bcfv</Viewpoint></ViewPoint>
    </Viewpoints>
    {ABLAGE}
  </Topic>
</Markup>
"""
    listen = f"""{KOPF}<Extensions>
  <TopicTypes><TopicType>Issue</TopicType><TopicType>Request</TopicType></TopicTypes>
  <TopicStatuses><TopicStatus>Offen</TopicStatus><TopicStatus>In Bearbeitung</TopicStatus><TopicStatus>Geprüft</TopicStatus></TopicStatuses>
  <TopicLabels><TopicLabel>Rohbau</TopicLabel></TopicLabels>
  <Users><User>pruefung@example.org</User></Users>
</Extensions>
"""
    projekt = (
        f'{KOPF}<ProjectInfo><Project ProjectId="P-1"><Name>Prüfhaus</Name></Project></ProjectInfo>\n'
    )
    return [
        ("bcf.version", f'{KOPF}<Version VersionId="3.0"/>\n'),
        ("extensions.xml", listen),
        ("project.bcfp", projekt),
        (f"{A}/markup.bcf", markup),
        (f"{A}/viewpoint.bcfv", blick_auswahl(True)),
        (f"{A}/Schnitt.bcfv", blick_schnitt(True)),
        (f"{A}/snapshot.png", png()),
        (f"{B}/markup.bcf", zweites("Geprüft")),
        ("Zusatz/Protokoll.txt", "Unbekannte Datei, bleibt erhalten.\r\n"),
    ]


def packen(name, eintraege):
    with zipfile.ZipFile(ORT / name, "w") as z:
        for pfad, inhalt in eintraege:
            info = zipfile.ZipInfo(pfad, (2026, 12, 1, 9, 0, 0))
            info.create_system = 0
            ordner = inhalt is None
            info.compress_type = zipfile.ZIP_STORED if ordner else zipfile.ZIP_DEFLATED
            daten = b"" if ordner else inhalt
            z.writestr(info, daten.encode("utf-8") if isinstance(daten, str) else daten)


if __name__ == "__main__":
    packen("Fremd-2.1.bcfzip", fassung_21())
    packen("Fremd-3.0.bcf", fassung_30())
