import io
import hashlib
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
import zipfile
from release_build import release_environment
from release_support import clean_cargo_package, project_version
from release_gate import HOSTED_RUNNER_PATTERNS, UPSTREAM_RUNNER_MEMBERS, find_sensitive, scan_content, scan_zip


class ReleaseTools(unittest.TestCase):
    def test_readme_executable_examples_have_translation_parity(self):
        import re
        root = Path(__file__).resolve().parent.parent
        blocks = lambda name: re.findall(r'```powershell\n(.*?)```', (root/name).read_text(encoding='utf-8'), re.S)
        self.assertEqual(blocks('README.md'), blocks('README.tr.md'))

    def test_explorer_page_follows_license(self):
        root = Path(__file__).resolve().parent.parent
        template = (root/'LICENSES/tauri-bundler/installer.nsi.hbs').read_text(encoding='utf-8')
        self.assertLess(template.index('!insertmacro MUI_PAGE_LICENSE'), template.index('!include "{{installer_hooks}}"'))
    def test_cargo_package_never_contains_local_source_paths(self):
        self.assertEqual(clean_cargo_package(r'convertine-core v1.2.3 (C:\Users\Builder\checkout)'), 'convertine-core v1.2.3')

    def test_version_comes_from_matching_project_configs(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root/'src-tauri').mkdir()
            (root/'Cargo.toml').write_text('[workspace.package]\nversion="9.2.3"\n')
            (root/'src-tauri/tauri.conf.json').write_text(json.dumps({'version':'9.2.3'}))
            self.assertEqual(project_version(root), '9.2.3')

    def test_gate_finds_both_encodings_case_insensitively(self):
        needles = {'profile': r'C:\Users\Builder', 'username': 'builder'}
        for data in [b'C:\\USERS\\BUILDER\\source.rs', 'C:\\uSeRs\\bUiLdEr\\file.rs'.encode('utf-16le')]:
            self.assertTrue(find_sensitive(data, needles))
        self.assertFalse(find_sensitive(b'libjxl / libwebp / SQLite', needles))

    def test_release_environment_maps_rust_and_native_sources(self):
        root = Path('C:/source/checkout')
        env = release_environment(root, {'USERPROFILE':'C:/Users/Builder'})
        self.assertIn('--remap-path-prefix=', env['CARGO_ENCODED_RUSTFLAGS'])
        self.assertIn('/experimental:deterministic', env['CFLAGS'])
        self.assertLess(env['CFLAGS'].index('/build/convertine/deps'), env['CFLAGS'].index('/build/user'))
        self.assertEqual(env['CFLAGS'], env['CXXFLAGS'])
        self.assertEqual(env.get('CC_SHELL_ESCAPED_FLAGS'), '1')

    def test_gate_inspects_compressed_zip_members(self):
        stream = io.BytesIO()
        with zipfile.ZipFile(stream, 'w', zipfile.ZIP_DEFLATED) as z:
            z.writestr('cli/tool.exe', b'private-builder-path')
        self.assertTrue(scan_zip(stream.getvalue(), {'username':'builder'}, 'fixture'))

    def test_gate_checks_archive_member_names_even_when_empty(self):
        stream = io.BytesIO()
        with zipfile.ZipFile(stream, 'w') as z:
            z.writestr('builder/private.txt', b'')
        self.assertTrue(scan_zip(stream.getvalue(), {'username':'builder'}, 'fixture'))

    def test_upstream_exception_requires_exact_asset_and_hosted_account(self):
        member = 'specialty/packages/numpy/__config__.py'
        worktree = HOSTED_RUNNER_PATTERNS['profile'] + '/private'
        data = worktree.encode('ascii')
        patterns = {**HOSTED_RUNNER_PATTERNS, 'worktree': worktree}
        with patch.dict(UPSTREAM_RUNNER_MEMBERS, {member: hashlib.sha256(data).hexdigest()}):
            self.assertEqual(scan_content(data, patterns, member), ['worktree'])
            self.assertEqual(scan_content(data, patterns, None), list(patterns))
            self.assertEqual(scan_content(data + b'!', patterns, member), list(patterns))

    def test_gate_casefolds_non_ascii_names_in_both_encodings(self):
        for encoding in ['utf-8', 'utf-16le']:
            self.assertTrue(find_sensitive('BÜILDER'.encode(encoding), {'user':'büilder'}))


if __name__ == '__main__':
    unittest.main()
