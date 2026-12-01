import hashlib
import importlib.util
import io
import json
from pathlib import Path
import platform
import struct
import subprocess
import sys
import tarfile
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'packaging'))
import distribute as dist
import repositories
spec = importlib.util.spec_from_file_location('rlc_installer', ROOT / 'packaging/linux/installer.py')
installer = importlib.util.module_from_spec(spec)
spec.loader.exec_module(installer)


@unittest.skipUnless(platform.system() == 'Linux' and platform.libc_ver()[0] == 'glibc', 'glibc Linux installer')
class InstallerTests(unittest.TestCase):
    def setUp(self):
        dist.WORK.mkdir(parents=True, exist_ok=True)
        self.temp = tempfile.TemporaryDirectory(dir=dist.WORK)
        self.addCleanup(self.temp.cleanup)
        self.base = Path(self.temp.name)
        self.prefix = self.base / 'User Space $ Price %'
        self.archive = self.base / 'fixture.tar.gz'
        self.checksums = self.base / 'SHA256SUMS'
        self.fixture()

    def fixture(self, label='initial'):
        files = {
            'usr/bin/rlc': '#!/bin/sh\nprintf "rlc fixture\\n"\n',
            'usr/share/doc/rlc/native-dependencies.json': '{"minimum_glibc":"2.1"}',
            'usr/share/doc/rlc/readme.txt': label,
            'usr/share/applications/' + dist.APP_ID + '.desktop': (ROOT / 'packaging/rlc.desktop').read_text(),
            'usr/share/icons/hicolor/scalable/apps/' + dist.APP_ID + '.svg': '<svg/>',
        }
        with tarfile.open(self.archive, 'w:gz') as tar:
            for name, value in files.items():
                value = value.encode()
                info = tarfile.TarInfo(name)
                info.mode = 0o755 if name.endswith('/bin/rlc') else 0o644
                info.size = len(value)
                tar.addfile(info, io.BytesIO(value))
        self.checksums.write_text(f'{installer.sha(self.archive)}  {self.archive.name}\n')

    def test_release_url_requires_https_except_loopback(self):
        for base in ['http://downloads.example.com', 'file:///tmp/release', 'http://localhost.example.com']:
            with self.subTest(base=base), self.assertRaises(ValueError):
                installer.release_base_url(base)
        self.assertEqual(installer.release_base_url('http://127.0.0.1:8000/'), 'http://127.0.0.1:8000')
        self.assertEqual(installer.release_base_url('https://example.com/releases/'), 'https://example.com/releases')

    def test_checksum_failure_does_not_create_installation(self):
        self.checksums.write_text('0' * 64 + '  fixture.tar.gz\n')
        with self.assertRaisesRegex(ValueError, 'checksum'):
            installer.install(self.archive, self.checksums, self.prefix)
        self.assertFalse(self.prefix.exists())

    def test_archive_rejects_escape_and_symlinks(self):
        for name, kind in [('usr/../../escape', tarfile.REGTYPE), ('usr/link', tarfile.SYMTYPE)]:
            with tarfile.open(self.archive, 'w:gz') as tar:
                info = tarfile.TarInfo(name)
                info.type = kind
                info.linkname = '/etc/passwd' if kind == tarfile.SYMTYPE else ''
                tar.addfile(info)
            with self.assertRaises(ValueError):
                installer.unpack(self.archive, self.base / 'extract')

    def test_install_uninstall_preserves_modified_and_unowned_files(self):
        installer.install(self.archive, self.checksums, self.prefix)
        readme = self.prefix / installer.PRIVATE / 'payload/usr/share/doc/rlc/readme.txt'
        readme.write_text('user modification')
        unrelated = self.prefix / installer.PRIVATE / 'payload/keep.txt'
        unrelated.write_text('user data')
        installer.uninstall(self.prefix)
        self.assertFalse((self.prefix / 'bin/rlc').exists())
        self.assertFalse((self.prefix / installer.MANIFEST).exists())
        self.assertEqual(readme.read_text(), 'user modification')
        self.assertEqual(unrelated.read_text(), 'user data')

    def test_unowned_launcher_is_never_replaced(self):
        (self.prefix / 'bin').mkdir(parents=True)
        existing = self.prefix / 'bin/rlc'
        existing.write_text('unrelated executable')
        with self.assertRaisesRegex(ValueError, 'unowned or modified'):
            installer.install(self.archive, self.checksums, self.prefix)
        self.assertEqual(existing.read_text(), 'unrelated executable')

    def test_upgrade_rollback_restores_previous_installation(self):
        installer.install(self.archive, self.checksums, self.prefix)
        old = installer.read_manifest(self.prefix)
        old_manifest = (self.prefix / installer.MANIFEST).read_bytes()
        self.fixture('new candidate')
        replace = installer.os.replace
        calls = 0
        def interrupted(source, destination):
            nonlocal calls
            calls += 1
            if calls == 3:
                raise OSError('injected replacement failure')
            return replace(source, destination)
        with patch.object(installer.os, 'replace', side_effect=interrupted):
            with self.assertRaisesRegex(OSError, 'injected'):
                installer.install(self.archive, self.checksums, self.prefix)
        self.assertEqual((self.prefix / installer.MANIFEST).read_bytes(), old_manifest)
        self.assertTrue(all(installer.sha(self.prefix / name) == digest for name, digest in old.items()))

    def test_standalone_shell_artifact_install_and_uninstaller(self):
        subprocess.run([sys.executable, str(ROOT / 'packaging/linux/make-installer.py')], check=True)
        script = dist.WORK / 'artifacts/rlc-install.sh'
        subprocess.run(['sh', str(script), '--archive', str(self.archive), '--checksums', str(self.checksums),
                        '--prefix', str(self.prefix)], check=True)
        subprocess.run([str(self.prefix / 'bin/rlc-uninstall')], check=True)
        self.assertFalse((self.prefix / 'bin/rlc').exists())


class DesktopAssetsTests(unittest.TestCase):
    def test_png_icon_exports_and_native_containers(self):
        assets = ROOT / 'packaging/assets'
        for size in [16,24,32,48,64,128,256,512,1024]:
            data = (assets / f'icons/{size}.png').read_bytes()
            self.assertEqual(data[:8], b'\x89PNG\r\n\x1a\n')
            self.assertEqual(struct.unpack('>II', data[16:24]), (size, size))
        self.assertEqual(len((assets / 'rlc-32.rgba').read_bytes()), 32*32*4)
        ico = (assets / 'rlc.ico').read_bytes()
        self.assertEqual(struct.unpack('<HHH', ico[:6]), (0,1,7))
        for i in range(7):
            *_, length, offset = struct.unpack('<BBBBHHII', ico[6+i*16:22+i*16])
            if i == 6:
                self.assertEqual(ico[offset:offset+8], b'\x89PNG\r\n\x1a\n')
            else:
                self.assertEqual(struct.unpack('<I', ico[offset:offset+4])[0], 40)
            self.assertLessEqual(offset+length, len(ico))
        icns = (assets / 'rlc.icns').read_bytes()
        self.assertEqual(icns[:4], b'icns')
        self.assertEqual(struct.unpack('>I', icns[4:8])[0], len(icns))
        offset = 8
        for tag in [b'icp4',b'icp5',b'icp6',b'ic07',b'ic08',b'ic09',b'ic10']:
            self.assertEqual(icns[offset:offset+4], tag)
            length = struct.unpack('>I', icns[offset+4:offset+8])[0]
            self.assertEqual(icns[offset+8:offset+16], b'\x89PNG\r\n\x1a\n')
            offset += length
        self.assertEqual(offset, len(icns))

    def test_apt_index_contains_actual_package_hash_and_release_index_hash(self):
        with tempfile.TemporaryDirectory(dir=dist.WORK) as temporary:
            base = Path(temporary)
            artifacts = base / 'assets'; artifacts.mkdir()
            package = artifacts / 'rlc.deb'; package.write_bytes(b'deb fixture')
            output = base / 'repo'; output.mkdir()
            with patch.object(repositories.subprocess, 'check_output', return_value='Package: rlc\nVersion: 0.1.0\nArchitecture: amd64\n'):
                repositories.apt(artifacts, output)
            index = output / 'dists/stable/main/binary-amd64/Packages'
            self.assertIn(hashlib.sha256(b'deb fixture').hexdigest(), index.read_text())
            self.assertIn(dist.sha256(index), (output / 'dists/stable/Release').read_text())


if __name__ == '__main__':
    unittest.main()
