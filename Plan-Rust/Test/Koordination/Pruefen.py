"""Unabhängige Strukturprüfung für die synthetischen lokalen BCF- und IDS-Dateien."""
from pathlib import Path
from uuid import UUID
from zipfile import ZipFile
from xml.etree import ElementTree as XML
import struct
import math

root = Path(__file__).resolve().parent


def read_topics(file):
    topics = {}
    with ZipFile(root / file) as archive:
        assert archive.testzip() is None
        assert XML.fromstring(archive.read("bcf.version")).get("VersionId") == "2.1"
        for name in archive.namelist():
            if not name.endswith("/markup.bcf"):
                continue
            folder, _ = name.split("/")
            root_xml = XML.fromstring(archive.read(name))
            topic = root_xml.find("Topic")
            key = topic.get("Guid")
            assert UUID(key) == UUID(folder) and key not in topics and topic.findtext("Title")
            view = root_xml.find("Viewpoints")
            png = archive.read(folder + "/" + view.findtext("Snapshot"))
            assert png.startswith(b"\x89PNG\r\n\x1a\n") and min(struct.unpack(">II", png[16:24])) > 50
            camera = XML.fromstring(archive.read(folder + "/" + view.findtext("Viewpoint")))
            assert camera.get("Guid") == view.get("Guid")
            for prop in ("CameraViewPoint","CameraDirection","CameraUpVector"):
                xyz = camera.find("OrthogonalCamera/" + prop)
                assert all(math.isfinite(float(xyz.findtext(c))) for c in "XYZ")
            targets = {v.get("IfcGuid") for v in camera.findall("./Components/Selection/Component")}
            assert targets and all(len(g) == 22 for g in targets)
            topics[key] = targets
    assert len(topics) == 3
    return topics


outgoing = read_topics("Pruefpunkte.bcfzip")
incoming = read_topics("Rueckmeldung.bcfzip")
assert outgoing.keys() == incoming.keys()
additional = sum(len(incoming[k] - outgoing[k]) for k in incoming)
assert additional == 1
ids = XML.parse(root / "Wandprofil.ids")
fields = ids.findall(".//{*}requirements/{*}property")
assert len(fields) == 5
text = (
    "BCF 2.1 · Ausgang und Rückmeldung mit drei identischen Themenkennungen.\n"
    "Je Thema lesbares XML, PNG-Kopf, Kameravektoren und Objektkennung geprüft.\n"
    "Ein zusätzlicher Objektverweis in der Antwort erkannt.\n"
    "IDS · fünf Eigenschaftsanforderungen im Profil gelesen.\n"
    "Strukturtest mit Python-Standardbibliothek. Schema und Nutzung in Fremdsoftware offen.\n"
)
(root / "Strukturtest.txt").write_text(text, encoding="utf-8")
print(text)
