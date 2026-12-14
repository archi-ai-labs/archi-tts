"""Process-wide singletons shared by the MCP tools and the web UI, so both use one set of
loaded models and one job queue."""

from __future__ import annotations

import sys
import threading
import time

from .engines.omnivoice_engine import OmniVoiceEngine
from .engines.vieneu_engine import VieNeuEngine
from .jobs import JobManager
from .pipeline import Renderer
from .voices import VoiceRegistry

registry = VoiceRegistry()
engines = {"vieneu": VieNeuEngine(), "omnivoice": OmniVoiceEngine()}
renderer = Renderer(registry, engines)
jobs = JobManager()


def start_idle_unloader(idle_s: float) -> threading.Thread | None:
    """Background thread that drops models unused for idle_s seconds (0 = off)."""
    if idle_s <= 0:
        return None

    def loop() -> None:
        while True:
            time.sleep(min(60.0, max(1.0, idle_s / 4)))
            for name, engine in engines.items():
                if engine.unload_if_idle(idle_s):
                    print(f"archi-tts: unloaded {name} after {idle_s:g}s idle", file=sys.stderr, flush=True)

    t = threading.Thread(target=loop, name="archi-tts-idle-unload", daemon=True)
    t.start()
    return t
