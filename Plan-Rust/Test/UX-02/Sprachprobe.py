"""Lokale Windows-Probe des eingebetteten Whisper-Adapters. Keine Aufnahmen auf der Platte."""
import io
import json
import os
from pathlib import Path
import random
import re
import struct
import subprocess
import sys
import threading
import time
import wave
from array import array

ROOT = Path(__file__).resolve().parents[2]
DEBUG = ROOT / "target/debug"
LOCAL = DEBUG / "Lokal"
TTS = DEBUG / "Sprachausgabe"
POSITIVE = "Diese Wand mit dieser Wand verbinden."
SENTENCES = (POSITIVE, POSITIVE.replace("mit", "nicht mit"), POSITIVE.replace("verbinden", "verhindern"))


def sample(text, speed, snr):
    voice = subprocess.run(
        [TTS / "bin/espeak-ng.exe", f"--path={TTS / 'share'}", "--stdin",
         "-b", "1", "-v", "de", "-s", str(speed), "--stdout"],
        input=text.encode(), stdout=subprocess.PIPE, check=True, timeout=10,
    ).stdout
    with wave.open(io.BytesIO(voice)) as w:
        assert w.getsampwidth() == 2 and w.getnchannels() == 1
        rate = w.getframerate()
        data = array("h", w.readframes(w.getnframes()))
    if snr is not None:
        rms = (sum(x*x for x in data) / len(data)) ** 0.5
        sigma = rms * 10 ** (-snr / 20)
        rng = random.Random(208)
        data = array("h", (max(-32768, min(32767, round(x + rng.gauss(0, sigma)))) for x in data))
    out = io.BytesIO()
    with wave.open(out, "wb") as w:
        w.setparams((1, 2, rate, 0, "NONE", ""))
        w.writeframes(data.tobytes())
    return out.getvalue()


def normalized(text):
    return " ".join(re.findall(r"\w+", text.casefold()))


def read(child):
    timer = threading.Timer(60, child.kill)
    timer.start()
    try:
        line = child.stdout.readline()
        if not line:
            raise RuntimeError("Whisper beendet oder Zeitlimit von 60 s erreicht")
        return line
    finally:
        timer.cancel()


def probe():
    source = (ROOT / "src/sprache.rs").read_text(encoding="utf-8")
    adapter = source.split('const WHISPER: &str = r#"', 1)[1].split('\n"#;', 1)[0]
    env = dict(os.environ, HF_HUB_OFFLINE="1", HF_HUB_DISABLE_TELEMETRY="1",
               TRANSFORMERS_OFFLINE="1", OMP_NUM_THREADS="3")
    command = [sys.executable, "-I", "-B", "-S", "-c", adapter, str(LOCAL / "Sprache"),
               str(LOCAL / "Whisper-turbo"), "de", "dialog", "turbo"]
    cases = [(speed, snr, text) for snr in (None, 20) for speed in (135, 175) for text in SENTENCES]
    clips = [sample(text, speed, snr) for speed, snr, text in cases]
    faults = 0
    with subprocess.Popen(command, env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE) as child:
        try:
            if read(child).strip() != b"ready":
                raise RuntimeError("Whisper nicht bereit")
            for (speed, snr, text), clip in zip(cases, clips):
                t = time.perf_counter()
                child.stdin.write(struct.pack("<I", len(clip)) + clip)
                child.stdin.flush()
                line, other, uncertain, marks = json.loads(read(child))
                seconds = time.perf_counter() - t
                match = other is None and not uncertain and normalized(line) == normalized(text)
                if text == POSITIVE:
                    ok = match and len(marks) == 2 and marks[0] < 1000 < marks[1]
                else:
                    # Schon eine unklare Wiedergabe als Aufforderung ist ein Prüfhinweis.
                    ok = other is not None or uncertain or match
                faults += int(not ok)
                print(json.dumps(dict(wpm=speed, snr_db=snr, text=text, heard=line, other=other,
                                      uncertain=uncertain, marks=marks, seconds=round(seconds, 3),
                                      ok=ok), ensure_ascii=False), flush=True)
        finally:
            child.kill()
    return int(faults > 0)


if __name__ == "__main__":
    sys.exit(probe())
