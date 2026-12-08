# Test fixtures

`electron-userdata/` is the `localStorage` part of a Chromium profile (Chromium's
LevelDB backend, the same one Electron uses), produced by loading a `file://` page in
Chromium that stored the original app's keys:

| key                                | value                                         |
|------------------------------------|-----------------------------------------------|
| `keytester-theme`                  | `dark`                                        |
| `keytester.sidebarOpen`            | `false`                                       |
| `keytester.reactionTimer.history`  | two entries (231 ms, 198 ms)                  |
| `keytester.clickSpeed.history`     | one entry (7.4 CPS)                           |
| `keytester.pollingRate.history`    | one entry (59 Hz)                             |
| `keytester.refreshRate.history`    | `[]`                                          |
| `unrelated-key`                    | `café — 😀` (stored as UTF-16, must be ignored) |

The `LOCK` and `LOG` files Chromium also writes are left out; they are not needed to
read the database.
