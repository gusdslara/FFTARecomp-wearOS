#!/usr/bin/env bash
# Falha se algum pacote distribuível contiver dados do jogo ou código gerado
# a partir dele ("bring your own ROM": a ROM entra no aparelho do usuário e a
# recompilação acontece lá).
#
# Uso: scripts/check-no-game-data.sh <arquivo-ou-pasta>...
#   Aceita .apk/.aab/.zip/.ipa, .tar/.tar.gz/.tgz e pastas (varridas inteiras).
#
# Bloqueia, em qualquer caminho dentro do pacote:
#   - ROM/saves/estados: .gba .agb .sav .sps .state .ss .ss0-.ss9
#   - saída do gba-pack (crates/pack): translation.dll/.so/.dylib,
#     recomp.pack.toml e o C gerado (src-c/)
#   - o jogo compilado por build-with-rom.sh (librcg_game.so) ou o marcador
#     RECOMP_PERSONAL_BUILD dentro de qualquer arquivo do pacote
#   - objetos compilados (.o/.obj), ex.: cache base-*/hot-*.o do Android
#     ou qualquer .o em assets/ ou payload/
#
# Usado no CI (build.yml/release.yml) e, à mão, nos APKs assinados localmente
# (ver README.md, "Building from source").
set -euo pipefail

if [ "$#" -eq 0 ]; then
  echo "uso: $0 <arquivo-ou-pasta>..." >&2
  exit 2
fi

# python3 no Linux/macOS; no runner Windows (Git Bash) pode ser só "python".
PY=python3
"$PY" -c '' 2>/dev/null || PY=python
exec "$PY" -I - "$@" <<'PY'
import os, re, sys, tarfile, zipfile

BAD = re.compile(r"""(?ix)
    \.(gba|agb|sav|sps|state|ss[0-9]?)$       # ROM, save, save state
  | (^|/)translation\.(dll|so|dylib)$         # gba-pack: tradução nativa do jogo
  | (^|/)recomp\.pack\.toml$                  # gba-pack: manifesto do pacote
  | (^|/)src-c/                               # gba-pack: C gerado a partir da ROM
  | \.(o|obj)$                                # código compilado (cache base-*/hot-*)
  | (^|/)librcg_game\.so$                     # build pessoal (build-with-rom.sh): o jogo compilado
""")

MARKER = b"RECOMP_" + b"PERSONAL_BUILD"

def marked(path):
    if os.path.isdir(path):
        for root, _, files in os.walk(path):
            for name in files:
                full = os.path.join(root, name)
                with open(full, "rb") as f:
                    if MARKER in f.read():
                        yield os.path.relpath(full, path).replace(os.sep, "/")
    elif zipfile.is_zipfile(path):
        with zipfile.ZipFile(path) as z:
            yield from (n for n in z.namelist() if MARKER in z.read(n))
    else:
        with tarfile.open(path) as t:
            yield from (m.name for m in t.getmembers() if m.isfile() and MARKER in t.extractfile(m).read())

def entries(path):
    if os.path.isdir(path):
        for root, _, files in os.walk(path):
            for name in files:
                yield os.path.relpath(os.path.join(root, name), path).replace(os.sep, "/")
        return
    if zipfile.is_zipfile(path):
        with zipfile.ZipFile(path) as z:
            yield from (n for n in z.namelist() if not n.endswith("/"))
        return
    try:
        with tarfile.open(path) as t:
            yield from (m.name for m in t.getmembers() if not m.isdir())
        return
    except tarfile.TarError:
        pass
    raise SystemExit(f"{path}: formato não suportado (use apk/zip/ipa/tar.gz ou pasta)")

failed = False
for path in sys.argv[1:]:
    if not os.path.exists(path):
        raise SystemExit(f"{path}: não existe")
    names = list(entries(path))
    bad = [n for n in names if BAD.search(n.lstrip("./"))]
    bad += [f"{n}: marcador de build pessoal" for n in marked(path) if n not in bad]
    if bad:
        failed = True
        print(f"FALHA {path}: dados do jogo ou código derivado:", file=sys.stderr)
        for n in bad:
            print(f"  {n}", file=sys.stderr)
    else:
        print(f"ok    {path} ({len(names)} arquivos)")
sys.exit(1 if failed else 0)
PY
