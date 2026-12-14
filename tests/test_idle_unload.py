"""Idle unload: a model unused for the configured time is dropped and reloads on next use."""

import threading

import numpy as np

from archi_tts.engines.base import Engine


class FakeEngine(Engine):
    name = "fake"
    sample_rate = 16000

    def __init__(self) -> None:
        super().__init__()
        self.loads = 0
        self.model = None

    def _load(self) -> None:
        self.loads += 1
        self.model = object()

    def _unload(self) -> None:
        self.model = None

    def _synth(self, text, voice, emotion, speed):
        assert self.model is not None
        return np.zeros(10, dtype=np.float32)


def test_not_loaded_is_left_alone():
    e = FakeEngine()
    assert e.unload_if_idle(0) is False


def test_recently_used_model_stays():
    e = FakeEngine()
    e.synth("a", None, None)
    assert e.unload_if_idle(600) is False
    assert e.loaded and e.model is not None


def test_idle_model_is_dropped_and_reloads_on_next_use():
    e = FakeEngine()
    e.synth("a", None, None)
    assert e.unload_if_idle(600, now=e._last_used + 601) is True
    assert not e.loaded and e.model is None
    e.synth("b", None, None)
    assert e.loaded and e.loads == 2


def test_busy_model_is_not_dropped():
    e = FakeEngine()
    e.ensure_loaded()
    held, release = threading.Event(), threading.Event()

    def hold():
        with e._lock:
            held.set()
            release.wait(5)

    t = threading.Thread(target=hold)
    t.start()
    held.wait(5)
    try:
        assert e.unload_if_idle(0, now=e._last_used + 10_000) is False
        assert e.loaded
    finally:
        release.set()
        t.join()


def test_zero_disables_the_unloader():
    from archi_tts.runtime import start_idle_unloader

    assert start_idle_unloader(0) is None
