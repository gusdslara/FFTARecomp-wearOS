"""Build the Android Rust core + separately loaded TinyCC (64 and 32 bits), then package the APK.

Windows host: Android SDK/NDK, Rust aarch64-linux-android
and armv7-linux-androideabi, Java, and a host
C compiler (gcc/clang) are required. All downloaded/generated code stays in target.
"""
from pathlib import Path
import argparse
import hashlib
import io
import os
import shutil
import subprocess
import sys
import urllib.request
import zipfile

WINDOWS = os.name == 'nt'
HOST_TAG = 'windows-x86_64' if WINDOWS else ('darwin-x86_64' if sys.platform == 'darwin' else 'linux-x86_64')
EXE = '.exe' if WINDOWS else ''
ROOT = Path(__file__).resolve().parents[1]
GRADLE = [ROOT / 'android/gradlew.bat'] if WINDOWS else ['sh', ROOT / 'android/gradlew']
REV = '43c7708b85681a2fd4451c8a541af4494a8919b2'
ARCHIVE_SHA256 = 'f660447b16d6e0efe27ba8a9122aa45ee950f84b574eeb8dd1e86bc8ad34c0ea'

# TinyCC generates code for the ABI it is built for, so each ABI ships its own libtcc.so. Most
# Galaxy Watches run a 32-bit userspace even on 64-bit cores: they need armeabi-v7a.
ABIS = {
    'arm64-v8a': {'rust': 'aarch64-linux-android', 'clang': 'aarch64-linux-android24',
                  'interp': '/system/bin/linker64', 'defines': '#define TCC_TARGET_ARM64 1\n'},
    # EABI, VFP registers, soft-float calling convention (Android's armeabi-v7a).
    'armeabi-v7a': {'rust': 'armv7-linux-androideabi', 'clang': 'armv7a-linux-androideabi24',
                    'interp': '/system/bin/linker',
                    'defines': '#define TCC_TARGET_ARM 1\n#define TCC_ARM_EABI 1\n#define TCC_ARM_VFP 1\n'},
    'x86_64': {'rust': 'x86_64-linux-android', 'clang': 'x86_64-linux-android24',
               'interp': '/system/bin/linker64', 'defines': '#define TCC_TARGET_X86_64 1\n'},
}
# What the FFTA apps ship. x86_64 (emulators) is for the shells that ask for it (scripts/engine.py).
APP_ABIS = ('arm64-v8a', 'armeabi-v7a')


def run(args, **kwargs):
    subprocess.run([str(a) for a in args], check=True, cwd=ROOT, **kwargs)


def toolchain(sdk, ndk):
    bin_dir = Path(sdk).resolve() / 'ndk' / ndk / 'toolchains/llvm/prebuilt' / HOST_TAG / 'bin'
    if not bin_dir.is_dir():
        raise RuntimeError(f'NDK toolchain not found: {bin_dir}')
    return bin_dir


def tinycc_source():
    """Downloads (once), checks and unpacks the pinned TinyCC; returns (source folder, archive)."""
    cache = ROOT / 'target/android-tcc'
    cache.mkdir(parents=True, exist_ok=True)
    archive = cache / 'source.zip'
    if not archive.exists():
        print(f'Downloading TinyCC {REV}', flush=True)
        archive.write_bytes(urllib.request.urlopen(
            f'https://codeload.github.com/TinyCC/tinycc/zip/{REV}', timeout=60).read())
    data = archive.read_bytes()
    if hashlib.sha256(data).hexdigest() != ARCHIVE_SHA256:
        raise RuntimeError('TinyCC archive checksum mismatch; refusing to compile')
    source = cache / f'tinycc-{REV}'
    if not (source / 'conftest.c').is_file():  # a cache restore can leave an incomplete tree
        with zipfile.ZipFile(io.BytesIO(data)) as files:
            for name in files.namelist():
                target = (cache / name).resolve()
                if not target.is_relative_to(cache.resolve()):
                    raise RuntimeError('Invalid archive path')
            files.extractall(cache)
    host_cc = shutil.which('gcc') or shutil.which('clang')
    if not host_cc:
        raise RuntimeError('A host gcc or clang is required to build TinyCC c2str')
    run([host_cc, '-DC2STR', source / 'conftest.c', '-o', cache / f'c2str{EXE}'])
    run([cache / f'c2str{EXE}', source / 'include/tccdefs.h', source / 'tccdefs_.h'])
    return source, archive


def tinycc_config(abi):
    target = ABIS[abi]
    return f'''#define TCC_VERSION "0.9.28-43c7708"
{target['defines']}#define TCC_TARGET_ANDROID 1
#define CONFIG_TCCDIR ""
#define CONFIG_TCC_SYSINCLUDEPATHS ""
#define CONFIG_TCC_LIBPATHS ""
#define CONFIG_TCC_CRTPREFIX ""
#define CONFIG_TCC_ELFINTERP "{target['interp']}"
#define CONFIG_TCC_PREDEFS 1
'''


def build_libraries(bin_dir, source, abi, package, library, destination):
    """libtcc.so and one Rust cdylib for `abi`, copied to `destination`."""
    target = ABIS[abi]
    destination = Path(destination).resolve()
    destination.mkdir(parents=True, exist_ok=True)
    (source / 'config.h').write_text(tinycc_config(abi))
    run([bin_dir / f'clang{EXE}', f"--target={target['clang']}", '-shared', '-fPIC', '-O2',
         '-Wl,-z,max-page-size=16384', '-Wl,-soname,libtcc.so', '-o', destination / 'libtcc.so',
         source / 'libtcc.c', '-ldl', '-lm'])
    env = os.environ.copy()
    prefix = 'CARGO_TARGET_' + target['rust'].upper().replace('-', '_')
    env[prefix + '_LINKER'] = str(bin_dir / (f"{target['clang']}-clang" + ('.cmd' if WINDOWS else '')))
    flags = ['-Clink-arg=-Wl,-z,max-page-size=16384', f'-Clink-arg=-Wl,-soname,{library}']
    if abi == 'armeabi-v7a':  # NEON and hardware division: the oldest core among 32-bit watches
        flags.append('-Ctarget-cpu=cortex-a7')
    env[prefix + '_RUSTFLAGS'] = ' '.join(flags)
    run(['cargo', 'build', '--release', '--locked', '-p', package, '--lib', '--target', target['rust']], env=env)
    shutil.copy2(ROOT / 'target' / target['rust'] / 'release' / library, destination / library)


def build(sdk, ndk, native_only=False, wear=False, release=False, abis=APP_ABIS):
    sdk = Path(sdk).resolve()
    bin_dir = toolchain(sdk, ndk)
    source, archive = tinycc_source()
    env = os.environ.copy()
    configs = {}
    for abi in abis:
        configs[abi] = tinycc_config(abi)
        build_libraries(bin_dir, source, abi, 'gba-android', 'libgba_android.so',
                        ROOT / 'android/app/src/main/jniLibs' / abi)
    # Supply complete upstream source + build settings with the replaceable LGPL library.
    notices = ROOT / 'android/app/src/main/assets/licenses/tinycc'
    notices.mkdir(parents=True, exist_ok=True)
    shutil.copy2(source / 'COPYING', notices / 'COPYING')
    shutil.copy2(archive, notices / 'source.zip')
    (notices / 'config.h').unlink(missing_ok=True)
    for abi, config in configs.items():
        (notices / f'config-{abi}.h').write_text(config)
    shutil.copy2(Path(__file__), notices / 'build_android.py')
    (notices / 'SOURCE.txt').write_text(
        f'TinyCC {REV}\nhttps://github.com/TinyCC/tinycc/tree/{REV}\n'
        'LGPL-2.1-or-later, dynamically loaded as libtcc.so.\n'
        'Unmodified upstream source is in source.zip; build settings are alongside it.\n')
    for name in ('LICENSE', 'LICENSE-MIT', 'LICENSE-APACHE', 'THIRD_PARTY_NOTICES.md'):
        source_notice = ROOT / 'Licenses' / name
        if source_notice.is_file():
            shutil.copy2(source_notice, notices.parent / name)
    if native_only:
        return
    (ROOT / 'android/local.properties').write_text('sdk.dir=' + str(sdk).replace('\\', '/') + '\n')
    kind = 'release' if release else 'debug'
    task = kind.capitalize()
    suffix = '' if release else '-preview'
    run([*GRADLE, '-p', ROOT / 'android', f':app:assemble{task}', ':app:testDebugUnitTest', '--console=plain'], env=env)
    destination = ROOT / f'APK/FFTARecomp-android{suffix}.apk'
    destination.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(ROOT / f'android/app/build/outputs/apk/{kind}/app-{kind}.apk', destination)
    digest = hashlib.sha256(destination.read_bytes()).hexdigest()
    (destination.parent / 'SHA256.txt').write_text(digest + '  ' + destination.name + '\n', encoding='utf-8')
    print(f'APK: {destination}\nSHA256: {digest}')
    if wear:
        # Wear OS front end: same native core and jniLibs, separate :wear module, plus the
        # :companion phone app (same application id, so both must be signed with the same key).
        run([*GRADLE, '-p', ROOT / 'android', f':wear:assemble{task}', f':companion:assemble{task}',
             '--console=plain'], env=env)
        outputs = (
            (f'android/wear/build/outputs/apk/{kind}/wear-{kind}.apk', f'FFTARecomp-wearos{suffix}.apk'),
            (f'android/companion/build/outputs/apk/{kind}/companion-{kind}.apk', f'FFTARecomp-wearos-companion{suffix}.apk'),
        )
        for built, name in outputs:
            out = ROOT / 'APK' / name
            shutil.copy2(ROOT / built, out)
            out_digest = hashlib.sha256(out.read_bytes()).hexdigest()
            with open(destination.parent / 'SHA256.txt', 'a', encoding='utf-8') as sums:
                sums.write(out_digest + '  ' + out.name + '\n')
            print(f'Wear OS APK: {out}\nSHA256: {out_digest}')

if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--sdk', default=os.environ.get('ANDROID_SDK_ROOT') or os.environ.get('ANDROID_HOME'))
    parser.add_argument('--ndk', default='28.2.13676358')
    parser.add_argument('--native-only', action='store_true')
    parser.add_argument('--abi', action='append', choices=APP_ABIS, help='default: all of them')
    parser.add_argument('--wear', action='store_true', help='also build the Wear OS APK (:wear) and its phone companion')
    parser.add_argument('--release', action='store_true',
                        help='build the APKs as release (signed with -PfftaSigning / FFTA_SIGNING_PROPERTIES)')
    args = parser.parse_args()
    if not args.sdk:
        parser.error('--sdk or ANDROID_HOME/ANDROID_SDK_ROOT is required')
    build(args.sdk, args.ndk, args.native_only, args.wear, args.release, args.abi or APP_ABIS)
