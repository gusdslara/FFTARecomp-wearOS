"""The recompiler as a library for game shells written in C (crates/recomp-capi).

engine.py libraries  --out DIR [--abi ABI]...      DIR/<abi>/{librecomp_gba.so,libtcc.so}, from no game at all
engine.py precompile --out DIR --rom ROM [--abi ABI]... [--seeds FILE] [--frames N]
                                                   DIR/<abi>/librcg_game.so, from the player's own ROM

librcg_game.so is code derived from the game: it is for the personal build of whoever owns the ROM
and is never published (it carries the RECOMP_PERSONAL_BUILD marker, which release checks refuse).
"""
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import argparse
import os
import shutil
import subprocess
import tempfile

from build_android import ABIS, EXE, ROOT, build_libraries, run, tinycc_source, toolchain


def precompile(bin_dir, rom, abis, out, seeds=None, frames=3600, jobs=0):
    """Translates the ROM once and compiles the result with the NDK's Clang for each ABI."""
    jobs = jobs or max(1, (os.cpu_count() or 2) // 2)
    run(['cargo', 'build', '--release', '--locked', '-p', 'recomp-runtime', '--bin', 'rcg-export'])
    with tempfile.TemporaryDirectory(prefix='rcg-') as work:
        work = Path(work)
        run([ROOT / f'target/release/rcg-export{EXE}', '--rom', Path(rom).resolve(), '--out', work,
             '--frames', frames, '--autoplay', *(['--seeds', Path(seeds).resolve()] if seeds else [])])
        sources = sorted(work.glob('*.c'))
        for abi in abis:
            target = f"--target={ABIS[abi]['clang']}"
            objects = work / abi
            objects.mkdir()
            print(f'Compiling the game for {abi} ({len(sources)} files)', flush=True)

            def one(source):
                output = objects / (source.stem + '.o')
                subprocess.run([str(bin_dir / f'clang{EXE}'), target, '-O2', '-w', '-fPIC', '-fno-strict-aliasing',
                                '-fvisibility=hidden', '-c', str(source), '-o', str(output)], check=True)
                return output
            with ThreadPoolExecutor(jobs) as pool:
                built = list(pool.map(one, sources))
            destination = Path(out).resolve() / abi
            destination.mkdir(parents=True, exist_ok=True)
            run([bin_dir / f'clang{EXE}', target, '-shared', '-s', '-Wl,-z,max-page-size=16384',
                 '-Wl,-soname,librcg_game.so', '-o', destination / 'librcg_game.so', *built])


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('command', choices=('libraries', 'precompile'))
    parser.add_argument('--out', required=True)
    parser.add_argument('--abi', action='append', choices=sorted(ABIS))
    parser.add_argument('--rom')
    parser.add_argument('--seeds')
    parser.add_argument('--frames', type=int, default=3600)
    parser.add_argument('--jobs', type=int, default=0)
    parser.add_argument('--sdk', default=os.environ.get('ANDROID_SDK_ROOT') or os.environ.get('ANDROID_HOME'))
    parser.add_argument('--ndk', default='28.2.13676358')
    args = parser.parse_args()
    if not args.sdk:
        parser.error('--sdk or ANDROID_HOME/ANDROID_SDK_ROOT is required')
    if not shutil.which('cargo'):
        parser.error('Rust is required: https://rustup.rs')
    bin_dir = toolchain(args.sdk, args.ndk)
    abis = args.abi or ['arm64-v8a', 'armeabi-v7a']
    if args.command == 'precompile':
        if not args.rom:
            parser.error('precompile needs --rom')
        precompile(bin_dir, args.rom, abis, args.out, args.seeds, args.frames, args.jobs)
    else:
        source, _ = tinycc_source()
        for abi in abis:
            build_libraries(bin_dir, source, abi, 'recomp-capi', 'librecomp_gba.so', Path(args.out) / abi)
