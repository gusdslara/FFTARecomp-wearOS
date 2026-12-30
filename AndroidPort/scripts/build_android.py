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
}


def run(args, **kwargs):
    subprocess.run([str(a) for a in args], check=True, cwd=ROOT, **kwargs)


def build(sdk, ndk, native_only=False, wear=False, release=False):
    sdk = Path(sdk).resolve()
    ndk_root = sdk / 'ndk' / ndk
    bin_dir = ndk_root / 'toolchains/llvm/prebuilt' / HOST_TAG / 'bin'
    if not bin_dir.is_dir():
        raise RuntimeError(f'NDK toolchain not found: {bin_dir}')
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
    env = os.environ.copy()
    configs = {}
    for abi, target in ABIS.items():
        configs[abi] = f'''#define TCC_VERSION "0.9.28-43c7708"
{target['defines']}#define TCC_TARGET_ANDROID 1
#define CONFIG_TCCDIR ""
#define CONFIG_TCC_SYSINCLUDEPATHS ""
#define CONFIG_TCC_LIBPATHS ""
#define CONFIG_TCC_CRTPREFIX ""
#define CONFIG_TCC_ELFINTERP "{target['interp']}"
#define CONFIG_TCC_PREDEFS 1
'''
        (source / 'config.h').write_text(configs[abi])
        libraries = ROOT / 'android/app/src/main/jniLibs' / abi
        libraries.mkdir(parents=True, exist_ok=True)
        run([bin_dir / f'clang{EXE}', f"--target={target['clang']}", '-shared', '-fPIC', '-O2',
             '-Wl,-z,max-page-size=16384', '-Wl,-soname,libtcc.so', '-o', libraries / 'libtcc.so',
             source / 'libtcc.c', '-ldl', '-lm'])
        linker = 'CARGO_TARGET_' + target['rust'].upper().replace('-', '_') + '_LINKER'
        env[linker] = str(bin_dir / (f"{target['clang']}-clang" + ('.cmd' if WINDOWS else '')))
        run(['cargo', 'build', '--release', '--locked', '-p', 'gba-android',
             '--target', target['rust']], env=env)
        native = ROOT / 'target' / target['rust'] / 'release/libgba_android.so'
        shutil.copy2(native, libraries / native.name)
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
    run([*GRADLE, '-p', ROOT / 'android', ':app:assembleDebug',
         ':app:testDebugUnitTest', '--console=plain'], env=env)
    apk = ROOT / 'android/app/build/outputs/apk/debug/app-debug.apk'
    destination = ROOT / 'APK/FFTARecomp-android-arm64-preview.apk'
    destination.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(apk, destination)
    digest = hashlib.sha256(destination.read_bytes()).hexdigest()
    (destination.parent / 'SHA256.txt').write_text(digest + '  ' + destination.name + '\n', encoding='utf-8')
    print(f'APK: {destination}\nSHA256: {digest}')
    if wear:
        # Wear OS front end: same native core and jniLibs, separate :wear module, plus the
        # :companion phone app (same application id, so both must be signed with the same key).
        kind = 'release' if release else 'debug'
        task = kind.capitalize()
        run([*GRADLE, '-p', ROOT / 'android', f':wear:assemble{task}', f':companion:assemble{task}',
             '--console=plain'], env=env)
        suffix = '' if release else '-preview'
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
    parser.add_argument('--wear', action='store_true', help='also build the Wear OS APK (:wear) and its phone companion')
    parser.add_argument('--release', action='store_true',
                        help='build the Wear OS APKs as release (signed with -PfftaSigning / FFTA_SIGNING_PROPERTIES)')
    args = parser.parse_args()
    if not args.sdk:
        parser.error('--sdk or ANDROID_HOME/ANDROID_SDK_ROOT is required')
    build(args.sdk, args.ndk, args.native_only, args.wear, args.release)
