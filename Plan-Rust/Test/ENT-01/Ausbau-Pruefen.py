"""Leseprüfung der H1-Standardvariante. Aufruf mit Original und Ausbaudatei."""
from importlib.util import module_from_spec, spec_from_file_location
from pathlib import Path
import math
import sys

spec = spec_from_file_location("haus", Path(__file__).with_name("H1-Pruefen.py"))
haus = module_from_spec(spec)
spec.loader.exec_module(haus)
check = haus.check


def verify(original, variant):
    old, source = haus.load(original)
    new, target = haus.load(variant)
    check(source == target and len(target) == 53, "Grundrissobjekte oder Bezug geändert")
    check(new["site"]["land"] == old["site"]["land"], "Vermessung geändert")
    cut = new["site"]["work"]["totals"]["cut"]
    check(math.isclose(cut, 609.7512666667, abs_tol=0.001), "Aushub prüfen")
    levels = new["house"]["levels"]
    pit = new["site"]["work"]["design"]["points"]
    rim = {node["code"]: node for node in pit["points"] if node["code"].startswith("KGR")}
    check(len(rim) == 8, "Sohle und Böschungskante")
    base = new["site"]["datum"] - levels[0]["clear"] - sum(
        level["plate"][key] for level in levels[:2] for key in ("finish", "slab")
    )
    for index in range(4):
        check(math.isclose(rim[f"KGR0{index}"]["z"], base), "Unterkante der Kellerplatte")
        point = rim[f"KGR1{index}"]
        x, y = point["p"]["x"], point["p"]["y"]
        check(math.isclose(point["z"], 640.1 + 0.01 * x - 0.09 * y), "Höhe der Böschungskante")
    check(math.isclose(base, 636.77), "Sohlenbezug")
    fit = new["volumes"]["fit"]
    stairs = new["house"]["stairs"]
    check(len(stairs) == 2, "Treppen fehlen")
    for flight in stairs:
        i = flight["lower"]
        top = levels[i + 1]["plate"]
        clear = levels[i]["clear"]
        rise = (clear + top["slab"] + top["finish"]) / flight["rises"]
        head = clear - rise * flight["covered"]
        check(head >= fit["landing"]["head"], "Kopfhöhe prüfen")
        print(f"Lauf {i + 1} · {rise * 1000:.2f} mm Steigung · {head:.3f} m frei")
    roof, = new["volumes"]["bodies"]
    links = fit["attic"]
    check(links["host"] == roof["id"] == old["volumes"]["bodies"][0]["id"], "Dach-ID")
    check({c["id"] for c in roof["cuts"]} == {links["dormer"], links["light"]}, "Dachöffnungen")
    area = sum((c["hi"]["x"] - c["lo"]["x"]) * (c["hi"]["y"] - c["lo"]["y"])
               for c in roof["cuts"])
    check(math.isclose(area, 6.45), "Projizierte Öffnungen")
    check(len(new["walls"]) == 12, "Außenwandzahl")
    for wall in new["walls"].values():
        check(wall["insulation"] == fit["layers"]["wand"], "Wanddämmung")
        check(sum(wall[k] for k in ("inside", "core", "insulation", "outside")) == 300, "Wandstärke")
    for level in levels:
        p = level["plate"]
        check(math.isclose((p["finish"] - p["screed"] - p["top"]) * 1000,
                           fit["layers"]["tritt"]), "Trittschall")
    print(f"53 Objekte unverändert · 12 Wände · {area:.2f} m² Dachöffnungen im Grundriss · {cut:.2f} m³ Aushub")


if __name__ == "__main__":
    verify(*sys.argv[1:])
