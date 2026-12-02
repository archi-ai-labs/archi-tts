# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses
[Semantic Versioning](https://semver.org/).

## [1.2.1] - 2026-12-02

### Added

- README: how to call archi-tts from your own app, over MCP (HTTP on port 8766) or the voice
  page's JSON API (port 8770), with each tool's parameters and the job shape they return.
- `examples/mcp_client.py` (MCP SDK) and `examples/web_api.py` (standard library only).

### Fixed

- The guide video now plays inline on GitHub; it used to link to an MP4 that GitHub will not show.

## [1.2.0] - 2026-12-02

### Added

- Voice page redesigned with the Archi AI Labs "Nhuộm chàm" brand: one column, a voice picker
  with diacritic-insensitive search, filters and samples, a half-body pixel avatar per voice, a
  visible text field, and a footer linking the lab website and GitHub.
- `/api/voices` (web page) reports the `edition`.
- A 68-second guide video built with Remotion (`video/`), narrated by archi-tts itself, cut into
  per-step GIFs for the README.
- README banner, badges, headline numbers and a three-step quick start.

## [1.1.0] - 2026-11-20

### Added

- Two editions. **lite** (new default): the 15 built-in VieNeu voices only, ~1.3 GB on disk and
  ~1.4 GB of RAM, no torch. **full**: adds OmniVoice voice cloning, emotion clips and `add_voice`
  (~5.3 GB). Switch with `archi-tts-bootstrap --full` / `--lite` or `install.sh --full` / `--lite`.
- `list_voices` reports the `edition`; in lite, cloned voices and `add_voice` return an error that
  says how to install full.

### Changed

- OmniVoice moved to the optional `full` extra (`uv sync --extra full`).
- Installs made before editions existed keep OmniVoice (detected as full).
- Scripts are validated before a job is queued, so errors return at once.
- `install.sh --uninstall` removes the plugin by its marketplace id `archi-tts@archi-ai-labs`.

- CI runs only on pull requests into `main` and on version tags, and skips docs- and
  benchmark-only changes; day-to-day work happens on `develop`.

## [0.1.0] - 2026-11-19

### Added

- MCP server for local Vietnamese (Northern accent) text-to-speech: VieNeu-TTS v3 Turbo
  for built-in voices, OmniVoice (Vietnamese fine-tune) for voices cloned from reference clips.
- Tools: `list_voices`, `speak`, `synthesize_script`, `job_status`, `preview_voice`,
  `check_text`, `add_lexicon_entry`, `add_voice`.
- Multi-voice dubbing scripts with emotions, pauses, emphasis, speed, pitch and volume;
  WAV (48 kHz, −16 LUFS), MP3 and SRT export; per-sentence cache; background job queue.
- Number/date/abbreviation normalization (sea-g2p) and a per-engine pronunciation lexicon.
- Claude Code plugin: installs disabled (`defaultEnabled: false`); a SessionStart hook sets up
  `~/.archi-tts` in the background on first enabled session; `setup` skill; MCP launcher.
- `install.sh` for cloned repos: Claude Desktop registration and an optional shared HTTP server.
