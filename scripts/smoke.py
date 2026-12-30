"""End-to-end release gate against a single executable, with an isolated data volume."""

import base64, json, os, pathlib, subprocess, sys, tempfile, time, urllib.request, urllib.error
from contextlib import contextmanager

addr = "127.0.0.1:18371"
key = "test-only-neutts-server"


def request(path, body=None, status=200, auth=True):
    req = urllib.request.Request(
        "http://" + addr + path,
        headers={
            "Content-Type": "application/json",
            "Authorization": "Bearer " + (key if auth else ""),
        },
        data=json.dumps(body).encode() if body is not None else None,
    )
    try:
        with urllib.request.urlopen(req, timeout=120) as response:
            assert response.status == status
            return response.read()
    except urllib.error.HTTPError as e:
        if e.code != status:
            raise RuntimeError(e.read()) from e
        assert "error" in json.load(e)


@contextmanager
def server(env):
    p = subprocess.Popen([sys.argv[1]], env=env)
    try:
        for _ in range(150):
            assert p.poll() is None
            try:
                assert b"NeuTTS Mini Box" in request("/")
                break
            except OSError:
                time.sleep(0.2)
        else:
            raise TimeoutError()
        yield
    finally:
        p.terminate()
        p.wait(timeout=10)


with tempfile.TemporaryDirectory() as data:
    env = dict(os.environ, NEUTTS_DATA=data, NEUTTS_BIND=addr, NEUTTS_API_KEY=key)
    models = pathlib.Path(data) / "models"
    speech = "/v1/audio/speech"
    text = "欢迎来到声音工作室，今天是美好的一天。"
    req = dict(input=text, model="tts-1", voice="wei")
    with server(env):
        request("/api/voices", status=401, auth=False)
        catalog = json.loads(request("/v1/models"))["data"]
        assert {item["id"] for item in catalog} >= {"neutts-mini-1", "tinyasr"}
        request("/api/asr/models", dict(language="zh"), status=401, auth=False)
        pack = json.loads(request("/api/asr/models", dict(language="zh")))[0]
        assert pack["status"] == "Missing" and not (models / "asr").exists()
        request("/api/asr/models", dict(language="unknown"), status=400)
        helper = pathlib.Path(data) / "runtime" / ("neko-tinyasr.exe" if os.name == "nt" else "neko-tinyasr")
        subprocess.run([helper, "--version"], check=True, timeout=10)
        assert b"getUserMedia" in request("/app.js")
        assert all(
            f["status"] == "Valid"
            for f in json.loads(request("/api/models", dict(source="check")))
        )
        assert (
            subprocess.run(
                [sys.argv[1]],
                env={**env, "NEUTTS_BIND": "127.0.0.1:0"},
                timeout=15,
                capture_output=True,
            ).returncode
            != 0
        )
        request(speech, dict(req, response_format="invalid"), 400)
        assert request(speech, req)[0] == 255
        assert request(speech, dict(req, response_format="wav")).startswith(b"RIFF")
        pcm = request(speech, dict(req, response_format="pcm"))
        assert len(pcm) > 48000
        voice = dict(
            name="reader", language="zh", text=text, pcm=base64.b64encode(pcm).decode()
        )
        request("/api/voices", voice)
        request("/api/voices", voice, 400)
        before = {p: p.stat().st_mtime_ns for p in models.glob("*.gguf")}
        assert len(before) == 3
    with server(env):
        assert all(p.stat().st_mtime_ns == ts for p, ts in before.items())
        assert b"reader" in request("/api/voices")
        assert (
            len(request(speech, dict(req, voice="reader", response_format="wav")))
            > 1000
        )
print(
    "PASS: auth, API, speech, encoding, single writer, restart and persistent models/voices"
)
