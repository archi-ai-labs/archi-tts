"""OpenAI-compatible /v1 speech endpoints (engines stubbed: no models are loaded)."""

import pytest
from starlette.testclient import TestClient

from archi_tts import config, web
from archi_tts.runtime import registry, renderer


@pytest.fixture
def client(monkeypatch):
    calls = []

    def fake_render(segments, progress=None):
        calls.append(segments)
        return b"RIFF-fake-wav"

    monkeypatch.setattr(renderer, "render_wav_bytes", fake_render)
    c = TestClient(web.app)
    c.calls = calls
    return c


def test_models(client):
    r = client.get("/v1/models")
    assert r.status_code == 200
    assert r.json()["data"][0]["id"] == "archi-tts"


def test_voices_full_edition_lists_clones(client):
    ids = {v["id"] for v in client.get("/v1/audio/voices").json()["voices"]}
    assert {"ngoc_huyen", "lan"} <= ids


def test_voices_lite_edition_hides_clones(client, monkeypatch):
    monkeypatch.setattr(config, "edition", lambda: "lite")
    ids = {v["id"] for v in client.get("/v1/audio/voices").json()["voices"]}
    assert "ngoc_huyen" in ids and "lan" not in ids


def test_speech_returns_wav(client):
    r = client.post("/v1/audio/speech", json={"model": "chatterbox-turbo", "input": "Xin chào.",
                                              "voice": "Ngọc Huyền", "response_format": "wav", "speed": 1.2})
    assert r.status_code == 200
    assert r.headers["content-type"] == "audio/wav"
    assert r.content == b"RIFF-fake-wav"
    (seg,) = client.calls[-1]
    assert (seg.voice, seg.speed) == ("ngoc_huyen", 1.2)


@pytest.mark.parametrize("voice", ["", "default", None])
def test_speech_default_voice(client, voice):
    assert client.post("/v1/audio/speech", json={"input": "Xin chào.", "voice": voice}).status_code == 200
    assert client.calls[-1][0].voice == registry.default


@pytest.mark.parametrize("body, status", [
    ({"input": "", "voice": "ngoc_huyen"}, 400),
    ({"input": "x" * 5000, "voice": "ngoc_huyen"}, 400),
    ({"input": "Xin chào.", "voice": "khong_co"}, 400),
])
def test_speech_rejects(client, body, status):
    r = client.post("/v1/audio/speech", json=body)
    assert r.status_code == status
    assert r.json()["error"]["message"]


def test_speech_clone_needs_full(client, monkeypatch):
    monkeypatch.setattr(config, "edition", lambda: "lite")
    r = client.post("/v1/audio/speech", json={"input": "Xin chào.", "voice": "lan"})
    assert r.status_code == 400 and "full" in r.json()["error"]["message"]


def test_speech_engine_error_is_500(client, monkeypatch):
    def boom(segments, progress=None):
        raise RuntimeError("engine down")

    monkeypatch.setattr(renderer, "render_wav_bytes", boom)
    r = client.post("/v1/audio/speech", json={"input": "Xin chào.", "voice": "ngoc_huyen"})
    assert r.status_code == 500 and "engine down" in r.json()["error"]["message"]
