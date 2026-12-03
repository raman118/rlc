import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tarfile
import tempfile
import types
import unittest
from unittest.mock import patch
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'packaging'))
import distribute as dist
import catalog
from windows_installer import nsis_script, wix_document


class DistributionTests(unittest.TestCase):
    def setUp(self):
        dist.WORK.mkdir(parents=True, exist_ok=True)
        self.temp = tempfile.TemporaryDirectory(dir=dist.WORK)
        self.base = Path(self.temp.name)
        self.addCleanup(self.temp.cleanup)

    def test_loader_absolute_path_is_normalized_and_never_bundled(self):
        result = types.SimpleNamespace(stdout='libass.so.9 => /a path/libass.so.9 (0x123)\n/lib64/ld-linux-x86-64.so.2 => /usr/lib/ld-linux-x86-64.so.2 (0x456)\n')
        with patch.object(dist.subprocess, 'run', return_value=result):
            items = dist.elf_dependencies(Path('rlc'))
        self.assertEqual(items[0], ('libass.so.9', Path('/a path/libass.so.9')))
        self.assertEqual(items[1][0], 'ld-linux-x86-64.so.2')
        self.assertTrue(dist.SYSTEM_ELF.match(items[1][0]))
        with patch.object(dist.subprocess, 'run', return_value=types.SimpleNamespace(stdout='libbad.so => not found')):
            with self.assertRaises(ValueError):
                dist.elf_dependencies(Path('rlc'))

    def test_native_ffmpeg_requires_lgpl_without_gpl_or_nonfree_flags(self):
        native = self.base / 'native'
        (native / 'lib').mkdir(parents=True)
        (native / 'sources.json').write_bytes((ROOT / 'packaging/native/sources.json').read_bytes())
        (native / 'lib/libavutil.so').touch()
        cases = [('GPL version 3', '--disable-gpl'), ('LGPL version 2.1', '--enable-gpl'),
                 ('LGPL version 2.1', '--enable-nonfree')]
        for license_name, configuration in cases:
            handle = types.SimpleNamespace(avutil_license=lambda: license_name.encode(),
                                           avutil_configuration=lambda: configuration.encode())
            with self.subTest(configuration=configuration), patch.object(dist.ctypes, 'CDLL', return_value=handle):
                with self.assertRaisesRegex(ValueError, 'non-LGPL'):
                    dist.require_lgpl(native)
        handle = types.SimpleNamespace(avutil_license=lambda: b'LGPL version 2.1 or later',
                                       avutil_configuration=lambda: b'--disable-gpl --disable-nonfree')
        with patch.object(dist.ctypes, 'CDLL', return_value=handle):
            self.assertEqual(dist.require_lgpl(native)['license'], 'LGPL version 2.1 or later')

    def test_copy_refuses_outside_destination(self):
        source = self.base / 'source'
        source.write_text('source')
        with self.assertRaises(ValueError):
            dist.copy(source, Path('/this-must-never-be-written-by-rlc'))

    def test_deb_is_readable_by_independent_ar_and_tar_tools(self):
        stage = self.base / 'root'
        (stage / 'usr/bin').mkdir(parents=True)
        (stage / 'usr/bin/rlc').write_text('#!/bin/sh\nexit 0\n')
        target = self.base / 'rlc.deb'
        dist.deb(stage, target, '2.42')
        names = subprocess.check_output(['ar', 't', target], text=True).splitlines()
        self.assertEqual(names, ['debian-binary', 'control.tar.gz', 'data.tar.gz'])
        self.assertEqual(subprocess.check_output(['ar', 'p', target, 'debian-binary']), b'2.0\n')
        control = self.base / 'control.tar.gz'
        control.write_bytes(subprocess.check_output(['ar', 'p', target, 'control.tar.gz']))
        with tarfile.open(control) as tar:
            text = tar.extractfile('control').read().decode()
            self.assertIn('libc6 (>= 2.42)', text)
            self.assertIn('fontconfig-config', text)
            self.assertIn('libxkbcommon-x11-0', text)
            self.assertIn('Architecture: amd64', text)
        payload = self.base / 'payload.tar.gz'
        payload.write_bytes(subprocess.check_output(['ar', 'p', target, 'data.tar.gz']))
        with tarfile.open(payload) as tar:
            self.assertEqual(tar.extractfile('usr/bin/rlc').read(), b'#!/bin/sh\nexit 0\n')
            self.assertTrue(all(not p.name.startswith('/') and '..' not in Path(p.name).parts for p in tar.getmembers()))

    def test_nsis_uninstall_and_file_associations_preserve_other_data(self):
        stage = self.base / 'payload'
        stage.mkdir()
        (stage / 'rlc-launcher.exe').write_bytes(b'test fixture')
        (stage / 'a $ b.txt').write_bytes(b'test fixture')
        script = nsis_script(stage, self.base / 'setup.exe', '0.1.0')
        uninstall = script.split('Section "Uninstall"', 1)[1]
        self.assertNotIn('RMDir /r', uninstall)
        self.assertNotIn('Delete "$INSTDIR\\*', uninstall)
        self.assertIn('Delete "$INSTDIR\\a $$ b.txt"', uninstall)
        self.assertIn('\\.mp4\\OpenWithProgids', script)
        self.assertNotIn('WriteRegStr HKCU "Software\\Classes\\.mp4"', script)
        self.assertIn('Section /o "Desktop shortcut"', script)
        self.assertIn('MUI_FINISHPAGE_RUN', script)
        self.assertIn('MUI_ICON', script)

    def test_msi_all_file_references_are_owned_and_per_user(self):
        stage = self.base / 'payload'
        stage.mkdir()
        for name in ['rlc.exe', 'rlc-launcher.exe', 'rlc.ico']:
            (stage / name).write_bytes(b'test fixture')
        root = ET.fromstring(wix_document(stage, '0.1.0'))
        namespace = {'w': 'http://wixtoolset.org/schemas/v4/wxs'}
        self.assertEqual(root.find('w:Package', namespace).attrib['Scope'], 'perUser')
        self.assertEqual({p.attrib['Id'] for p in root.findall('.//w:File', namespace)} & {'Launcher'}, {'Launcher'})
        desktop = root.find('.//w:Component[@Id="DesktopIntegration"]', namespace)
        self.assertEqual(desktop.attrib['Condition'], 'INSTALLDESKTOPSHORTCUT = 1')
        for registry in root.findall('.//w:RegistryValue', namespace):
            self.assertEqual(registry.attrib['Root'], 'HKCU')
            if '\\Classes\\.' in registry.attrib['Key']:
                self.assertTrue(registry.attrib['Key'].endswith('\\OpenWithProgids'))

    def test_catalog_uses_actual_asset_hashes_and_refuses_missing_files(self):
        assets = self.base / 'assets'
        assets.mkdir()
        with self.assertRaises(ValueError):
            catalog.generate(assets, self.base / 'catalog')
        for suffix in ['linux-x86_64.tar.gz', 'windows-x86_64-setup.exe', 'macos-arm64.dmg', 'macos-x86_64.dmg']:
            (assets / f'rlc-{dist.version()}-{suffix}').write_bytes(suffix.encode())
        (assets / f'rlc-{dist.version()}-linux-build.json').write_text('{"minimum_glibc":"2.42"}')
        catalog.generate(assets, self.base / 'catalog')
        manifest = next((self.base / 'catalog/winget').rglob('*.yaml'))
        data = json.loads(manifest.read_text())
        expected = hashlib.sha256(b'windows-x86_64-setup.exe').hexdigest().upper()
        self.assertEqual(data['Installers'][0]['InstallerSha256'], expected)
        self.assertIn('glibc>=2.42', (self.base / 'catalog/aur/rlc-bin/PKGBUILD').read_text())

    def test_windows_recipe_does_not_require_deferred_macos_assets(self):
        assets = self.base / 'windows-assets'
        assets.mkdir()
        binary = assets / f'rlc-{dist.version()}-windows-x86_64-setup.exe'
        binary.write_bytes(b'real fixture bytes for hash verification')
        output = self.base / 'catalog'
        catalog.generate(assets, output, ('windows',))
        manifest = json.loads(next((output / 'winget').rglob('*.yaml')).read_text())
        self.assertEqual(manifest['Installers'][0]['InstallerSha256'], dist.sha256(binary).upper())
        self.assertFalse((output / 'homebrew').exists())

    def test_glibc_floor_uses_numeric_version_order(self):
        with patch.object(dist.subprocess, 'check_output', return_value='GLIBC_2.9 GLIBC_2.42 GLIBC_2.3'):
            self.assertEqual(dist.glibc_requirement([Path('test')]), '2.42')

    def test_linux_recipe_does_not_wait_for_other_platform_builds(self):
        assets = self.base / 'linux-assets'
        assets.mkdir()
        (assets / f'rlc-{dist.version()}-linux-x86_64.tar.gz').write_bytes(b'linux fixture')
        (assets / f'rlc-{dist.version()}-linux-build.json').write_text('{"minimum_glibc":"2.44","minimum_gcc":13}')
        output = self.base / 'catalog'
        catalog.generate(assets, output, ('linux',))
        self.assertTrue((output / 'aur/rlc-bin/PKGBUILD').is_file())
        self.assertFalse((output / 'homebrew').exists())
        pkgbuild = (output / 'aur/rlc-bin/PKGBUILD').read_text()
        self.assertIn("options=('!strip' '!debug')", pkgbuild)
        self.assertIn("'fontconfig'", pkgbuild)
        self.assertIn("'bubblewrap'", pkgbuild)
        self.assertIn("'libxkbcommon-x11'", pkgbuild)

    def test_old_container_requirements_come_from_actual_symbols(self):
        with patch.object(dist.subprocess, 'check_output', return_value='GLIBC_2.17 GLIBC_2.35'):
            self.assertEqual(dist.glibc_requirement([Path('baseline-fixture')]), '2.35')
        with patch.object(dist.subprocess, 'check_output', return_value='GLIBCXX_3.4.29'):
            self.assertEqual(dist.gcc_requirement([Path('baseline-fixture')]), 11)

    def test_gcc_requirement_tracks_bundled_cpp_dependencies(self):
        with patch.object(dist.subprocess, 'check_output', return_value='GLIBCXX_3.4.30 GLIBCXX_3.4.34'):
            self.assertEqual(dist.gcc_requirement([Path('test')]), 15)
        with patch.object(dist.subprocess, 'check_output', return_value='GLIBCXX_3.4.99'):
            with self.assertRaises(ValueError):
                dist.gcc_requirement([Path('test')])

    def test_windows_reviewed_native_dll_wins_over_host_fallback(self):
        native = self.base / 'native'
        host = self.base / 'host'
        native.mkdir(); host.mkdir()
        (native / 'avcodec-63.dll').write_bytes(b'LGPL native fixture')
        (host / 'avcodec-63.dll').write_bytes(b'host fixture must not ship')
        binary = self.base / 'rlc.exe'
        binary.write_bytes(b'fixture')
        with patch.object(dist, 'pe_dependencies', side_effect=lambda p, _: ['avcodec-63.dll'] if p == binary else []):
            dist.bundle_pe(binary, self.base / 'out', [native, host], Path('objdump'))
        self.assertEqual((self.base / 'out/avcodec-63.dll').read_bytes(), b'LGPL native fixture')

    def test_linux_refuses_host_ffmpeg_despite_reviewed_native_prefix(self):
        native = self.base / 'native'
        with patch.object(dist, 'elf_dependencies', return_value=[('libavcodec.so.63', Path('/host/libavcodec.so.63'))]):
            with self.assertRaisesRegex(ValueError, 'refusing a host'):
                dist.bundle_elf(self.base / 'rlc', self.base / 'out', native)

    def test_macho_rpath_dependency_is_relocated_recursively(self):
        original = self.base / 'native/libcodec.dylib'
        original.parent.mkdir()
        original.write_bytes(b'native test fixture')
        binary = self.base / 'app/Contents/MacOS/rlc'
        binary.parent.mkdir(parents=True)
        binary.write_bytes(b'executable test fixture')
        destination = self.base / 'app/Contents/Frameworks'
        destination.mkdir()
        def deps(path):
            return ['@rpath/libcodec.dylib']
        with patch.object(dist, 'macho_dependencies', side_effect=deps), \
             patch.object(dist.subprocess, 'check_output', return_value=''), \
             patch.object(dist, 'run') as run:
            records = dist.bundle_macho(binary, destination, [original.parent])
        self.assertEqual([r['name'] for r in records], ['libcodec.dylib'])
        self.assertEqual((destination / original.name).read_bytes(), original.read_bytes())
        self.assertTrue(any('@executable_path/../Frameworks/libcodec.dylib' in c.args[0] for c in run.call_args_list))

    def test_checksum_file_covers_every_artifact_except_itself(self):
        (self.base / 'a.zip').write_bytes(b'a')
        (self.base / 'SHA256SUMS').write_text('old checksums')
        dist.checksums(types.SimpleNamespace(directory=self.base))
        self.assertEqual((self.base / 'SHA256SUMS').read_text(), f'{hashlib.sha256(b"a").hexdigest()}  a.zip\n')


if __name__ == '__main__':
    unittest.main()
