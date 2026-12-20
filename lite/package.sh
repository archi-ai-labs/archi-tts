#!/bin/zsh
# Builds the archi-tts-lite kit for a GitHub release: dist/archi-tts-lite-<version>-macos-arm64.tar.gz
# and its .sha256. The kit is everything but the model files, which `archi-tts-lite fetch` downloads
# from Hugging Face (models.json pins them by revision and SHA-256):
#   bin/archi-tts-lite             this crate, release build
#   lib/libonnxruntime.dylib       ONNX Runtime 1.32.0 (MIT), from the onnxruntime wheel uv.lock pins
#   g2p/sea_g2p.bin                sea-g2p 0.10.0 dictionary (Apache-2.0)
#   voices/voices_v3_turbo.json    VieNeu-TTS 3.8.5 preset voices (Apache-2.0)
#   models.json, LICENSES/, README.txt
# The three borrowed files are taken from ../.venv (run `uv sync` first) and must match the hashes
# below, so a kit is the same whoever builds it.
set -euo pipefail
here=${0:A:h}
cd "$here"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
site=../.venv/lib/python3.11/site-packages
ort_sha=fa585fabbea65b823b9a8f7e27d46aee3989d1be7e36b528203d3a1fd613aae7
g2p_sha=4346e690d0711ebc5231e7a42c5c88aaf6e40377e894b4617c018fd81c6f4096
voices_sha=e1f13cd2c2e0d29fdab5e15bfd7a30f3d7b768e6132bb43dd2b853f8efefdce9

take() { # source, sha256, destination
  local got; got=$(shasum -a 256 "$1" | cut -d' ' -f1)
  [[ "$got" == "$2" ]] || { echo "package.sh: $1 has SHA-256 $got, expected $2" >&2; exit 1; }
  cp "$1" "$3"
}

# The home folder is written as ~ in the binary (panic messages carry source paths): a release must not
# carry the user name of the Mac it was built on. Checked again on the finished file below.
RUSTFLAGS="--remap-path-prefix=$HOME=~" cargo build --release --bin archi-tts-lite
name=archi-tts-lite-$version-macos-arm64
stage=$(mktemp -d)/$name
mkdir -p "$stage"/{bin,lib,g2p,voices,LICENSES}
cp target/release/archi-tts-lite "$stage/bin/"
strip -x "$stage/bin/archi-tts-lite"
codesign --force --sign - "$stage/bin/archi-tts-lite"   # arm64 needs a signature; ad hoc is enough for a local binary
if strings "$stage/bin/archi-tts-lite" | grep -qF "$HOME"; then echo "package.sh: the binary still carries $HOME" >&2; exit 1; fi
take $site/onnxruntime/capi/libonnxruntime.1.32.0.dylib $ort_sha "$stage/lib/libonnxruntime.dylib"
take $site/sea_g2p/sea_g2p.bin $g2p_sha "$stage/g2p/sea_g2p.bin"
take $site/vieneu/assets/voices_v3_turbo.json $voices_sha "$stage/voices/voices_v3_turbo.json"
cp models.json "$stage/"
cp ../LICENSE "$stage/LICENSES/archi-tts.txt"
cp $site/onnxruntime/LICENSE "$stage/LICENSES/onnxruntime.txt"
cp $site/onnxruntime/ThirdPartyNotices.txt "$stage/LICENSES/onnxruntime-third-party-notices.txt"
cp $site/sea_g2p-0.10.0.dist-info/licenses/LICENSE "$stage/LICENSES/sea-g2p.txt"
cp $site/vieneu-3.8.5.dist-info/licenses/LICENSE "$stage/LICENSES/vieneu.txt"
cat > "$stage/README.txt" <<EOF
archi-tts-lite $version: Vietnamese text to speech on a Mac (Apple silicon), no Python.

  bin/archi-tts-lite fetch          download the model files (~520 MB, listed in models.json)
  bin/archi-tts-lite voices         the 25 preset voices
  bin/archi-tts-lite say "Xin chào." --voice ngoc_huyen --out hello.wav
  bin/archi-tts-lite serve --port 8771
      GET /v1/audio/voices, POST /v1/audio/speech {"input": "...", "voice": "ngoc_huyen"} -> WAV

Model: VieNeu-TTS v3 Turbo (pnnbao-ump/VieNeu-TTS-v3-Turbo, Apache-2.0) and the MOSS audio
tokenizer decoder (OpenMOSS-Team/MOSS-Audio-Tokenizer-Nano-ONNX, Apache-2.0), downloaded from
Hugging Face at the revisions in models.json. Licenses of the bundled parts are in LICENSES/.
Source: https://github.com/archi-ai-labs/archi-tts (lite/)
EOF
mkdir -p dist
# Owner written as root: the archive must not carry the user name of this Mac either.
COPYFILE_DISABLE=1 tar --uid 0 --gid 0 --uname root --gname wheel -C "${stage:h}" -czf "dist/$name.tar.gz" "$name"
(cd dist && shasum -a 256 "$name.tar.gz" > "$name.tar.gz.sha256")
rm -rf "${stage:h}"
ls -l "dist/$name.tar.gz" | awk '{print $5, $9}'
cat "dist/$name.tar.gz.sha256"
