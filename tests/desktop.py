"""Check desktop profile isolation without launching the editor or using a session bus."""

import json
import os
from pathlib import Path
import shutil
import sqlite3
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]


class Desktop(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        home = Path(work.name)
        self.bin = home / ".local/bin"
        self.bin.mkdir(parents=True)
        self.launcher = self.bin / "openidea-vim-ime-dev"
        self.data = home / ".local/share"
        self.profile = self.data / "ai.l0ng.openidea.vimime"
        self.plugins = self.profile / "plugins"
        self.stock = self.data / "ai.l0ng.openidea/plugins"
        self.stock.mkdir(parents=True)
        self.env = dict(os.environ, HOME=str(home), XDG_DATA_HOME=str(self.data),
                        OPENIDEA_PLUGINS_DIR=str(self.stock), OPENIDEA_DATA_DIR=str(home))
        self.project = home / "test project"
        for name in ("plugin.toml", "dist/plugin.wasm", "scripts/desktop", "README.md", "LICENSE"):
            dest = self.project / name
            dest.parent.mkdir(exist_ok=True, parents=True)
            shutil.copy2(ROOT / name, dest)
        exe = self.project / "target/desktop/openidea"
        exe.parent.mkdir(parents=True)
        exe.write_text('#!/bin/sh\ntest -z "$OPENIDEA_DATA_DIR" && test -z "$OPENIDEA_PLUGINS_DIR" '
                       '&& test "$OPENIDEA_DISABLE_OS_SERVICE_CALLS" = 1 '
                       '&& test "$OPENIDEA_BOOT_SERVICE_DIR" = "$XDG_DATA_HOME/ai.l0ng.openidea.vimime/services" '
                       '&& test "$1" = "file name"\n')
        exe.chmod(0o755)
        helper = self.bin / "openidea-vim-ime"
        helper.symlink_to("/usr/bin/true")
        self.pin = {"path": str(helper), "hash": "a" * 64}
        self.subject = {"kind": "path", "value": str(self.project)}
        self.grant = {"pluginId": "upand0wn.vim-ime", "confirmed": True,
                      "granted": ["events", "events.input", "storage", "process:openidea-vim-ime"],
                      "binaries": {"process:openidea-vim-ime": self.pin}}
        self.script = self.project / "scripts/desktop"

    def invoke(self, *args, check=True):
        return subprocess.run([self.script, *args], env=self.env, check=check, capture_output=True)

    def test_isolated_install_launch_and_uninstall(self):
        stock = self.stock / "grants.json"
        other = {"kind": "path", "value": "/other"}
        stock.write_text(json.dumps({"format": 1, "grants": [
            [other, self.grant], [self.subject, self.grant]]}))
        before = stock.read_bytes()
        self.invoke("install", "--reuse-grant")
        ledger = json.loads((self.plugins / "grants.json").read_text())
        self.assertEqual(ledger["grants"], [[self.subject, self.grant]])
        db = self.profile / "localstorage/tauri_localhost_0.localstorage"
        conn = sqlite3.connect(db)
        self.addCleanup(conn.close)
        row = conn.execute("SELECT value FROM ItemTable WHERE key='openidea.vim.v1'").fetchone()
        self.assertTrue(json.loads(row[0].decode("utf-16le"))["enabled"])
        with conn:
            conn.execute("DELETE FROM ItemTable")
        self.invoke("install")
        self.assertEqual(conn.execute("SELECT count(*) FROM ItemTable").fetchone()[0], 0)
        subprocess.run([self.launcher, "file name"], check=True, env=self.env)
        self.invoke("uninstall")
        self.assertFalse(self.launcher.is_symlink())
        self.assertEqual(stock.read_bytes(), before)
        self.assertFalse((self.stock / "links.json").exists())
        self.assertTrue(db.exists())

    def test_refuses_collision_and_unrelated_pin(self):
        self.launcher.write_text("existing")
        self.assertNotEqual(self.invoke("install", check=False).returncode, 0)
        self.assertEqual(self.launcher.read_text(), "existing")
        self.launcher.unlink()
        self.pin["path"] = "/other"
        (self.stock / "grants.json").write_text(json.dumps({
            "format": 1, "grants": [[self.subject, self.grant]]}))
        self.assertNotEqual(self.invoke("install", "--reuse-grant", check=False).returncode, 0)
        self.assertFalse((self.plugins / "grants.json").exists())


if __name__ == "__main__":
    unittest.main()
