"""End-to-end tests of the desktop app on X11 (Linux).

    python3 -m unittest tests/e2e/desktop.py

Runs the release binary (KEY_TESTER_BIN, default target/release/key-tester) on a
private Xvfb display with software Vulkan if no GPU is available, injects input with
XTest and reads results from the app's own state.json and from the screen.

Needs: Xvfb, libXtst, a Vulkan or GL driver (mesa's lavapipe/llvmpipe will do), and
the Python packages Pillow and NumPy.
"""

import ctypes
import filecmp
import json
import math
import os
import shutil
import signal
import subprocess
import tempfile
import time
import unittest
from pathlib import Path

import numpy as np
from PIL import ImageGrab

ROOT = Path(__file__).resolve().parents[2]
BIN = Path(os.environ.get("KEY_TESTER_BIN", ROOT / "target/release/key-tester"))
FIXTURE = ROOT / "crates/key-tester-desktop/tests/fixtures/electron-userdata"
DISPLAY = os.environ.get("E2E_DISPLAY", ":91")
LAVAPIPE = Path("/usr/share/vulkan/icd.d/lvp_icd.json")

# Window coordinates at 1280×860 with the sidebar open (the original's layout).
START_POLLING = (610, 548)
POLLING_PAD = (610, 470)
KEY_A = (430, 548)

x11 = ctypes.CDLL("libX11.so.6")
xtst = ctypes.CDLL("libXtst.so.6")
x11.XOpenDisplay.restype = ctypes.c_void_p
x11.XOpenDisplay.argtypes = [ctypes.c_char_p]
x11.XFlush.argtypes = [ctypes.c_void_p]
x11.XCloseDisplay.argtypes = [ctypes.c_void_p]
x11.XKeysymToKeycode.argtypes = [ctypes.c_void_p, ctypes.c_ulong]
x11.XKeysymToKeycode.restype = ctypes.c_ubyte
xtst.XTestFakeMotionEvent.argtypes = [ctypes.c_void_p, ctypes.c_int, ctypes.c_int, ctypes.c_int,
                                      ctypes.c_ulong]
xtst.XTestFakeButtonEvent.argtypes = [ctypes.c_void_p, ctypes.c_uint, ctypes.c_int, ctypes.c_ulong]
xtst.XTestFakeKeyEvent.argtypes = [ctypes.c_void_p, ctypes.c_uint, ctypes.c_int, ctypes.c_ulong]
x11.XDefaultRootWindow.argtypes = [ctypes.c_void_p]
x11.XDefaultRootWindow.restype = ctypes.c_ulong
x11.XQueryPointer.argtypes = [ctypes.c_void_p, ctypes.c_ulong] + [ctypes.c_void_p] * 7
x11.XSetInputFocus.argtypes = [ctypes.c_void_p, ctypes.c_ulong, ctypes.c_int, ctypes.c_ulong]
XK_A = 0x61
REVERT_TO_PARENT = 2


class Desktop(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        if not BIN.exists():
            raise unittest.SkipTest(f"{BIN} not built (cargo build --release)")
        cls.xvfb = subprocess.Popen(
            ["Xvfb", DISPLAY, "-screen", "0", "1280x860x24", "-nolisten", "tcp"],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        for _ in range(50):
            cls.dpy = x11.XOpenDisplay(DISPLAY.encode())
            if cls.dpy:
                break
            time.sleep(0.1)
        else:
            cls.xvfb.kill()
            raise RuntimeError("Xvfb did not start")

    @classmethod
    def tearDownClass(cls):
        x11.XCloseDisplay(cls.dpy)
        cls.xvfb.terminate()
        cls.xvfb.wait()

    def setUp(self):
        self.data = Path(tempfile.mkdtemp())
        self.app = None

    def tearDown(self):
        if self.app and self.app.poll() is None:
            self.stop()
        shutil.rmtree(self.data, ignore_errors=True)

    # -- helpers ---------------------------------------------------------------

    def launch(self, *args):
        env = dict(os.environ, DISPLAY=DISPLAY, RUST_LOG="info")
        if LAVAPIPE.exists() and "VK_ICD_FILENAMES" not in os.environ:
            env["VK_ICD_FILENAMES"] = str(LAVAPIPE)
        self.log = open(self.data.parent / f"{self.data.name}.log", "w")
        self.app = subprocess.Popen([str(BIN), "--data-dir", str(self.data), *args], env=env,
                                    stdout=self.log, stderr=subprocess.STDOUT)
        # The window is shown once its first frame is ready.
        blank = self.grab()
        deadline = time.monotonic() + 20
        while time.monotonic() < deadline:
            time.sleep(0.2)
            if (np.abs(self.grab() - blank).max(axis=2) > 8).mean() > 0.2:
                time.sleep(0.8)
                return
        self.fail("the window never appeared")

    def stop(self):
        self.app.send_signal(signal.SIGTERM)
        self.app.wait(timeout=10)
        self.log.close()

    def grab(self):
        return np.asarray(ImageGrab.grab(xdisplay=DISPLAY).convert("RGB"), dtype=np.int16)

    def pixel(self, x, y):
        return tuple(int(c) for c in self.grab()[y, x])

    def move(self, x, y):
        xtst.XTestFakeMotionEvent(self.dpy, -1, int(x), int(y), 0)
        x11.XFlush(self.dpy)

    def click(self, x, y):
        self.move(x, y)
        time.sleep(0.05)
        for down in (1, 0):
            xtst.XTestFakeButtonEvent(self.dpy, 1, down, 0)
            x11.XFlush(self.dpy)
            time.sleep(0.03)

    def focus_window_under_pointer(self):
        """Gives keyboard focus to the window under the pointer (there is no window manager)."""
        root, child = ctypes.c_ulong(), ctypes.c_ulong()
        ints = [ctypes.c_int() for _ in range(4)]
        mask = ctypes.c_uint()
        x11.XQueryPointer(self.dpy, x11.XDefaultRootWindow(self.dpy), ctypes.byref(root),
                          ctypes.byref(child), *(ctypes.byref(i) for i in ints), ctypes.byref(mask))
        self.assertNotEqual(child.value, 0, "no window under the pointer")
        x11.XSetInputFocus(self.dpy, child.value, REVERT_TO_PARENT, 0)
        x11.XFlush(self.dpy)
        time.sleep(0.3)

    def key(self, keysym, down):
        xtst.XTestFakeKeyEvent(self.dpy, x11.XKeysymToKeycode(self.dpy, keysym), down, 0)
        x11.XFlush(self.dpy)

    def state(self):
        return json.loads((self.data / "state.json").read_text())

    # -- tests -------------------------------------------------------------------

    def test_imports_electron_data_without_touching_it(self):
        shutil.copytree(FIXTURE / "Local Storage", self.data / "Local Storage")
        self.launch()
        self.stop()
        state = self.state()
        self.assertEqual(state["schemaVersion"], 1)
        self.assertEqual(state["theme"], "dark")
        self.assertIs(state["sidebarOpen"], False)
        self.assertEqual([e["value"] for e in state["history"]["reactionTimer"]], [231, 198])
        cmp = filecmp.dircmp(FIXTURE / "Local Storage/leveldb", self.data / "Local Storage/leveldb")
        self.assertEqual((cmp.left_only, cmp.right_only, cmp.diff_files), ([], [], []))

    def test_polling_rate_matches_an_exact_500hz_stream(self):
        self.launch("--page", "polling-rate")
        self.click(*START_POLLING)
        time.sleep(0.05)
        # 3.3 s of motion at exactly 500 Hz (busy-wait pacing) across the pad.
        period, start, n = 1 / 500, time.perf_counter(), 0
        while n * period < 3.3:
            while time.perf_counter() < start + n * period:
                pass
            angle = n * 0.05
            self.move(POLLING_PAD[0] + 150 * math.cos(angle), POLLING_PAD[1] + 150 * math.sin(angle))
            n += 1
        time.sleep(1.0)
        self.stop()
        [entry] = self.state()["history"]["pollingRate"]
        self.assertAlmostEqual(entry["value"], 500, delta=15)

    def test_held_key_lights_up_and_shortcuts_are_not_taken(self):
        self.launch("--page", "keyboard-tester")
        self.move(1270, 850)
        self.focus_window_under_pointer()
        before = self.pixel(*KEY_A)
        self.key(XK_A, 1)
        time.sleep(0.4)
        r, g, b = self.pixel(*KEY_A)
        self.key(XK_A, 0)
        self.assertTrue(g > 150 and r < 120 and b < 150, f"held key colour {(r, g, b)}, was {before}")
        time.sleep(0.4)
        self.assertEqual(self.app.poll(), None, "app still running")


if __name__ == "__main__":
    unittest.main()
