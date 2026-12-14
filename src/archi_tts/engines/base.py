from __future__ import annotations

import contextlib
import gc
import sys
import threading
import time
from abc import ABC, abstractmethod

import numpy as np

from ..voices import Voice


@contextlib.contextmanager
def quiet_stdout():
    """Route library prints/progress bars to stderr: stdout carries MCP stdio."""
    with contextlib.redirect_stdout(sys.stderr):
        yield


class Engine(ABC):
    name: str
    sample_rate: int
    native_speed: bool = False
    version: str = "1"   # bump to invalidate the cache

    def __init__(self) -> None:
        # Re-entrant: synth() loads and synthesizes under one hold, so an idle unload
        # can never land between the two.
        self._lock = threading.RLock()
        self._loaded = False
        self._last_used = 0.0

    def ensure_loaded(self) -> None:
        with self._lock:
            if not self._loaded:
                with quiet_stdout():
                    self._load()
                self._loaded = True
            self._last_used = time.monotonic()

    @property
    def loaded(self) -> bool:
        return self._loaded

    def unload_if_idle(self, idle_s: float, now: float | None = None) -> bool:
        """Drop the model when it has not been used for idle_s seconds. Skips (returns
        False) when not loaded, used recently, or busy right now."""
        if not self._lock.acquire(blocking=False):
            return False
        try:
            now = time.monotonic() if now is None else now
            if not self._loaded or now - self._last_used < idle_s:
                return False
            self._unload()
            self._loaded = False
        finally:
            self._lock.release()
        free_memory()
        return True

    @abstractmethod
    def _load(self) -> None: ...

    @abstractmethod
    def _unload(self) -> None:
        """Release every reference to the loaded model so it can be garbage-collected."""

    @abstractmethod
    def _synth(self, text: str, voice: Voice, emotion: str | None, speed: float) -> np.ndarray: ...

    def cache_key_parts(self, voice: Voice, emotion: str | None) -> list[str]:
        return [self.name, self.version, voice.id]

    def synth(self, text: str, voice: Voice, emotion: str | None, speed: float = 1.0) -> np.ndarray:
        with self._lock:
            self.ensure_loaded()
            with quiet_stdout():
                audio = self._synth(text, voice, emotion, speed)
            self._last_used = time.monotonic()
        return np.asarray(audio, dtype=np.float32).reshape(-1)


def free_memory() -> None:
    """Collect dropped model objects and hand MPS cache back to the system. Torch is only
    touched if something already imported it (the lite edition never does)."""
    gc.collect()
    torch = sys.modules.get("torch")
    if torch is not None and torch.backends.mps.is_available():
        torch.mps.empty_cache()
