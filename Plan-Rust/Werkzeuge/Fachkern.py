"""Verify the frozen public BUILDINGPHYSICS package and shared junction geometry."""
from pathlib import Path
import hashlib
import json

root = Path(__file__).resolve().parents[1]
package = root / "module/bauphysik"
pin = json.loads((package / "Paket.json").read_text(encoding="utf-8"))
expected = pin["files"]
actual = {p.relative_to(package).as_posix(): hashlib.sha256(p.read_bytes()).hexdigest()
          for p in package.rglob("*")
          if p.is_file() and p.name not in {"Paket.json", ".gitattributes"}}
changed = {p for p in set(expected) | set(actual) if expected.get(p) != actual.get(p)}
if changed:
    raise SystemExit("Fachkern prüfen: " + ", ".join(sorted(changed)))
shared = "Bibliothek/anschluesse.rs"
if (root.parent / shared).read_bytes() != (package / shared).read_bytes():
    raise SystemExit("Abweichende Anschlussgeometrie in PLAN")
print(pin["source"], pin["revision"], len(actual), "SHA-256 OK")
