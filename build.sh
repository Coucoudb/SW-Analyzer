#!/usr/bin/env bash
# Build the WASM app with trunk, then run wasm-opt on the final binary.
#
# Default build is MONO-thread (no +atomics): the UI delegates all heavy
# computation to a dedicated Web Worker (dist/optimizer-worker/), itself
# mono-thread. Shared memory / +atomics is only needed for wasm-bindgen-rayon
# in the UI, which we no longer use — and it is the source of the
# `RangeError: offset is out of bounds` on `Uint8Array.prototype.set.call`
# (stale cached view after memory.grow on a SharedArrayBuffer, because the
# glue's `byteLength === 0` resize check never fires on shared memory).
#
# The `--threads` mode (multi-threaded WASM via wasm-bindgen-rayon) REQUIRES,
# in addition to `+atomics`:
#   - `-C link-arg=--import-memory`  : the wasm memory must be IMPORTED (not
#     defined inline), so wasm-bindgen's threads transform can require it to
#     be `shared` (backed by a SharedArrayBuffer). Without it, wasm-bindgen
#     bails with "threading requires memory to be imported".
#   - `-C link-arg=--max-memory=<bytes>` : an imported memory must declare a
#     maximum, **in bytes and aligned to the 64 KiB page size**. 1 GiB =
#     1073741824 bytes (= 16384 pages).
#   - `-C link-arg=-zstack-size=<bytes>` : each worker needs its own stack;
#     2 MiB (default in wasm-bindgen) is fine.
#
# Usage: ./build.sh [--dev] [--threads]
#   (défaut)      : release WITHOUT +atomics → mono-thread, any static server.
#                   L'app UI tourne en mono-thread et délègue le calcul au
#                   worker dédié (dist/optimizer-worker/), lui aussi mono-thread :
#                   aucun besoin de SharedArrayBuffer ni de mémoire partagée.
#                   Évite le bug `RangeError: offset is out of bounds` sur
#                   `Uint8Array.prototype.set.call` lors des memory.grow sur
#                   mémoire partagée (cache getUint8ArrayMemory0 jamais rafraîchi
#                   car byteLength ne passe jamais à 0 sur un SharedArrayBuffer).
#   --threads     : release WITH +atomics + import-memory → multi-thread,
#                   MUST be served with serve.py (COOP/COEP).
#   --dev         : trunk build (dev, no +atomics).
set -euo pipefail
cd "$(dirname "$0")"

# Make sure the wasm-bindgen CLI matches the wasm-bindgen crate version
# (Cargo.lock pins 0.2.130). A mismatched CLI (e.g. the nix-provided 0.2.121)
# silently skips the threads transform and emits a NON-shared memory, which
# makes init_thread_pool fail at runtime with DataCloneError.
WB_VERSION=$(awk '/^name = "wasm-bindgen"$/{getline; if ($0 ~ /version/) {gsub(/[",]/, "", $3); print $3; exit}}' Cargo.lock)
export PATH="$HOME/.cargo/bin:$PATH"
if ! wasm-bindgen --version 2>/dev/null | grep -q "$WB_VERSION"; then
    echo "[build] installing wasm-bindgen-cli $WB_VERSION to match the crate..."
    cargo install wasm-bindgen-cli --version "$WB_VERSION" --locked --quiet || {
        echo "[build] WARNING: could not install wasm-bindgen-cli $WB_VERSION; using $(wasm-bindgen --version)" >&2
    }
fi
echo "[build] wasm-bindgen CLI: $(wasm-bindgen --version)"

# Default is now MONO-thread (THREADS=0): the UI no longer uses rayon /
# wasm-bindgen-rayon (calculation moved to a dedicated Web Worker), so
# +atomics / shared memory only introduces the stale-view RangeError.
THREADS=0
for arg in "$@"; do
    case "$arg" in
        --dev) DEV=1 ;;
        --threads) THREADS=1 ;;
        --no-threads) THREADS=0 ;;
    esac
done

if [ "${DEV:-0}" = "1" ]; then
    trunk build
elif [ "$THREADS" = "1" ]; then
    # Multi-threaded release (default for step 5).
    RUSTFLAGS="-C target-feature=+atomics,+bulk-memory,+mutable-globals \
               -C link-arg=--import-memory \
               -C link-arg=--max-memory=1073741824 \
               -C link-arg=-zstack-size=2097152" \
        trunk build --release
else
    RUSTFLAGS="-C target-feature=+bulk-memory,+mutable-globals" \
        trunk build --release
fi

# Copy static assets (monster icons downloaded by scripts/download_monster_images.py
# into public/monsters/) into dist/monsters/. Trunk's `[[assets]]` config copies
# `public/` only when it sits next to the Trunk.toml entry HTML; we copy
# explicitly here so it works regardless of the entry point location.
if [ -d public/monsters ]; then
    mkdir -p dist/monsters
    cp -r public/monsters/. dist/monsters/
    echo "[build] copied $(ls dist/monsters | wc -l) monster icons into dist/monsters/"
else
    echo "[build] WARNING: public/monsters/ missing — run 'python3 scripts/download_monster_images.py' first"
fi

# Build the optimizer worker crate (always mono-thread: the worker runs the
# DFS engine single-threaded; no +atomics needed, avoids shared-memory bugs).
RUSTFLAGS="-C target-feature=+bulk-memory,+mutable-globals" \
    cargo build -p optimizer-worker --release --target wasm32-unknown-unknown

# Generate JS bindings for the worker
WORKER_DIR="dist/optimizer-worker/pkg"

mkdir -p "$WORKER_DIR"

# Run wasm-bindgen for the worker
wasm-bindgen "target/wasm32-unknown-unknown/release/optimizer_worker.wasm" --out-dir "$WORKER_DIR" --target web --no-typescript

# Copy the worker JavaScript file to dist
mkdir -p "dist/optimizer-worker"
cp "worker/optimizer-worker.js" "dist/optimizer-worker/optimizer-worker.js"

# wasm-opt is SKIPPED for multi-thread (+atomics) builds: wasm-opt's optimizer
# rewrites the wasm in ways that break the shared-memory/atomics invariants
# rayon + crossbeam rely on inside worker threads (observed as
# `RuntimeError: unreachable` in wbg_rayon_start_worker). Mono-thread builds
# keep wasm-opt -O3 (no shared memory, safe to optimize).
if [ "${THREADS:-0}" = "0" ] || [ "${DEV:-0}" = "1" ]; then
    echo "[build] running wasm-opt -O3 on dist/*.wasm ..."
    for wasm in dist/*.wasm; do
        [ -e "$wasm" ] || continue
        if wasm-opt -O3 "$wasm" -o "$wasm.tmp" 2>/dev/null; then
            mv "$wasm.tmp" "$wasm"
            echo "[build] optimized $wasm ($(du -h "$wasm" | cut -f1))"
        else
            echo "[build] wasm-opt not available or failed, skipping optimization of $wasm"
            rm -f "$wasm.tmp"
        fi
    done
else
    echo "[build] multi-thread build: skipping wasm-opt (incompatible with +atomics shared memory)"
fi

# In a multi-thread build (--threads) the wasm memory import must be SHARED
# (flags & 0x02). rust-lld emits it non-shared because the precompiled std
# rlibs were built without atomics; wasm-bindgen's threads transform only
# patches the memory when it is already marked shared. Patch the flags byte
# directly: locate the env.memory import (kind=2) in the import section and
# set bit 1 of its flags. Skipped in the default mono-thread build.
if [ "$THREADS" = "1" ] && [ "${DEV:-0}" != "1" ]; then
    python3 - dist/*.wasm dist/*.js <<'PY'
import glob, re, sys

# --- Patch the .wasm: set the shared bit (0x02) on the env/imported memory ---
wasm_files = glob.glob("dist/*.wasm")
js_files = glob.glob("dist/*.js")

def ru(d, p):
    r = s = 0
    while True:
        b = d[p]; p += 1; r |= (b & 0x7F) << s
        if not (b & 0x80): break
        s += 7
    return r, p

for f in wasm_files:
    data = bytearray(open(f, "rb").read())
    pos = 8
    patched = False
    while pos < len(data):
        sid = data[pos]; pos += 1
        size, pos = ru(data, pos)
        if sid == 2:  # import section
            cnt, p = ru(data, pos)
            for _ in range(cnt):
                mlen, p = ru(data, p); p += mlen
                nlen, p = ru(data, p); p += nlen
                kind = data[p]; p += 1
                if kind == 2:  # memory import
                    flags_pos = p
                    flags, p = ru(data, p)
                    if not (flags & 0x02):
                        data[flags_pos] = flags | 0x02  # set shared bit
                        patched = True
                        print(f"[build] patched {f}: memory import flags {flags:#x} -> {flags | 0x02:#x} (shared)")
                    _, p = ru(data, p)  # min
                    if flags & 1:
                        _, p = ru(data, p)  # max
                elif kind == 0:
                    _, p = ru(data, p)
                elif kind == 1:
                    p += 1; fl = data[p-1]; _, p = ru(data, p)
                    if fl & 1: _, p = ru(data, p)
                elif kind == 3:
                    p += 1
            break
        pos += size
    if patched:
        open(f, "wb").write(data)

# --- Patch the .js: make the default WebAssembly.Memory shared ---
for f in js_files:
    src = open(f).read()
    patched_js, n = re.subn(
        r"new WebAssembly\.Memory\(\{([^}]*)\}\)",
        lambda m: f"new WebAssembly.Memory({{{m.group(1)},shared:true}})",
        src,
    )
    if n:
        open(f, "w").write(patched_js)
        print(f"[build] patched {f}: {n} WebAssembly.Memory instantiation(s) -> shared:true")

# --- Patch the .js: TextEncoder.encodeInto() REJECTS views backed by a
#     SharedArrayBuffer ("The provided Uint8Array value must not be shared").
#     Same class of bug as decodeText below: wasm-bindgen 0.2.130 only forces
#     the `encode()` polyfill when it detected a shared memory at CLI time.
#     Replace encodeInto with encode()+set() on shared memory (copies, but
#     correct), keeping the fast path otherwise. ---
for f in js_files:
    src = open(f).read()
    orig = src
    src = src.replace(
        "const ret = cachedTextEncoder.encodeInto(arg, view);",
        "const ret = (view.buffer instanceof SharedArrayBuffer)\n"
        "            ? (() => { const b = cachedTextEncoder.encode(arg);\n"
        "                 const n = Math.min(b.length, view.length);\n"
        "                 view.set(b.subarray(0, n));\n"
        "                 return { read: arg.length, written: n }; })()\n"
        "            : cachedTextEncoder.encodeInto(arg, view);",
    )
    if src != orig:
        open(f, "w").write(src)
        print(f"[build] patched {f}: SharedArrayBuffer-safe encodeInto in passStringToWasm0")

# --- Patch the .js: TextDecoder.decode() REJECTS views backed by a
#     SharedArrayBuffer ("The provided ArrayBufferView value must not be
#     shared"). wasm-bindgen 0.2.130 only emits `bytes.slice()` when it
#     detected a shared memory at CLI time, which fails here because
#     rust-lld emitted a non-shared import that we patch afterwards.
#     Fix: copy the bytes whenever the buffer IS a SharedArrayBuffer.
#     Same guard for the raw byte-array views handed back to JS. ---
for f in js_files:
    src = open(f).read()
    orig = src
    src = src.replace(
        "return cachedTextDecoder.decode(bytes);",
        "return cachedTextDecoder.decode(bytes.buffer instanceof SharedArrayBuffer ? bytes.slice() : bytes);",
    )
    src = src.replace(
        "return decodeText(getUint8ArrayMemory0().subarray(ptr, ptr + len));",
        "const __v = getUint8ArrayMemory0().subarray(ptr, ptr + len);\n"
        "    return decodeText(__v.buffer instanceof SharedArrayBuffer ? __v.slice() : __v);",
    )
    src = src.replace(
        "return getUint8ArrayMemory0().subarray(ptr / 1, ptr / 1 + len);",
        "const __a = getUint8ArrayMemory0().subarray(ptr / 1, ptr / 1 + len);\n"
        "    return __a.buffer instanceof SharedArrayBuffer ? __a.slice() : __a;",
    )
    if src != orig:
        open(f, "w").write(src)
        print(f"[build] patched {f}: SharedArrayBuffer-safe decodeText / string & byte views")

# --- Patch workerHelpers.js: the rayon worker does `await import('../../..')`
#     which resolves to the server ROOT (dist/) instead of the main glue
#     module, so the browser fetches index.html as a JS module and fails with
#     "MIME type text/html". Point the dynamic import at the sibling app-*.js
#     glue file instead. ---
import glob as _glob
for f in _glob.glob("dist/snippets/*/src/workerHelpers.js"):
    src = open(f).read()
    glue = _glob.glob("dist/app-*.js")
    if not glue:
        continue
    # workerHelpers.js lives at dist/snippets/<hash>/src/, so the glue module
    # dist/app-<hash>.js is FOUR levels up: ../../../.. from src/, i.e.
    # '../../..' relative to the snippets/<hash>/ directory that the browser
    # resolves against... in practice the correct relative path from
    # dist/snippets/<hash>/src/workerHelpers.js to dist/app-*.js is
    # '../../../app-*.js' (src -> <hash> -> snippets -> dist).
    target = "../../../" + glue[0].split("/", 1)[1]  # e.g. ../../../app-xxxx.js
    orig = src
    src = src.replace("await import('../../..')", f"await import('{target}')")
    if src != orig:
        open(f, "w").write(src)
        print(f"[build] patched {f}: worker dynamic import -> {target}")
PY
fi

# Sanity check for --threads builds only: with --import-memory the wasm module
# has NO memory section (id 5); the memory is an IMPORT (section id 2, kind 2)
# and must be shared (flags & 0x02), otherwise wasm-bindgen-rayon cannot clone
# it to workers. In the default mono-thread build the memory is DEFINED inline
# (section id 5, non-shared) and this check is skipped.
if [ "$THREADS" = "1" ] && [ "${DEV:-0}" != "1" ]; then
    python3 - "$PWD/dist" <<'PY'
import glob, sys
f = glob.glob(sys.argv[1] + "/*.wasm")[0]
data = open(f, "rb").read()
pos = 8
def ru(d, p):
    r = s = 0
    while True:
        b = d[p]; p += 1; r |= (b & 0x7F) << s
        if not (b & 0x80): break
        s += 7
    return r, p
while pos < len(data):
    sid = data[pos]; pos += 1
    size, pos = ru(data, pos)
    if sid == 5:  # defined memory section: only present without --import-memory
        sys.exit(f"[build] ERROR: {f} has a DEFINED memory section — --import-memory was not applied; check RUSTFLAGS")
    if sid == 2:  # import section: look for a memory import (kind 2)
        end = pos + size
        cnt, p = ru(data, pos)
        for _ in range(cnt):
            mlen, p = ru(data, p); mod = data[p:p+mlen]; p += mlen
            nlen, p = ru(data, p); name = data[p:p+nlen]; p += nlen
            kind = data[p]; p += 1
            if kind == 2:
                flags, p = ru(data, p)
                _, p = ru(data, p)  # min
                if flags & 1:
                    _, p = ru(data, p)  # max
                if not (flags & 0x02):
                    sys.exit(f"[build] ERROR: {f} memory import {mod.decode()}.{name.decode()} is NOT shared (flags={flags:#x}) — multi-thread build is broken; check wasm-bindgen CLI version and RUSTFLAGS")
                print(f"[build] OK: memory import {mod.decode()}.{name.decode()} is shared (flags={flags:#x})")
                sys.exit(0)
            elif kind == 0:
                _, p = ru(data, p)
            elif kind == 1:
                p += 1; fl = data[p-1]; _, p = ru(data, p)
                if fl & 1: _, p = ru(data, p)
            elif kind == 3:
                p += 1
        break
    pos += size
sys.exit(f"[build] ERROR: no memory import found in {f} — --import-memory was not applied; check RUSTFLAGS")
PY
    echo "[build] multi-thread build done — serve with: python3 serve.py (COOP/COEP REQUIRED)"
else
    echo "[build] mono-thread build done (no +atomics, no shared memory) — can be served by any static server"
fi
