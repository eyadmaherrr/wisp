# Wisp skin format

Skins are TOML files in `%USERPROFILE%\Wisp\skins\`. Each `.toml` file there is one widget window.
Save a file and Wisp reloads it within about a quarter of a second, with no restart.
If a skin has a mistake, that skin is skipped and the reason is written to `%USERPROFILE%\Wisp\wisp.log`.

Wisp has a tray icon. **Left-click** it to open **Wisp Hub**, where you switch widgets on and off,
pick Rainmeter skins, import `.rmskin` packages and change settings.
**Right-click** the tray icon or any widget for the quick menu: Open Wisp Hub, Hide/Show widgets
(while hidden, Wisp does no work at all), **Rainmeter skins**, Reload skins, Open Wisp skins folder,
Show skin problems, **Start with Windows** and Quit Wisp.
New tray icons start in the overflow (^) area. Drag it onto the taskbar to keep it visible.

Only one copy runs at a time. Launching `wisp.exe` again just shows the widgets of the copy already running.
`wisp.exe --autostart on` / `--autostart off` sets Start with Windows from a script, without opening Wisp.

Drag a widget to move it. Its position is remembered in `%USERPROFILE%\Wisp\positions.toml`.

Coordinates and sizes are in pixels at 100% scaling. Wisp scales them for high-DPI screens.
Colors are `#RRGGBB` or `#RRGGBBAA` (the last pair is opacity, `00` clear to `FF` solid).

## New in 0.2

The full, up-to-date guide is on the website (Wisp Hub › Widgets › Skin guide). Highlights:

- Widgets `hand` (analog clock hands), `calendar`, `visualizer` (audio spectrum), `wrap = true` on text,
  and `image` paths to programs, shortcuts or folders show their icon (app launchers).
- Weather (`temp`, `weather`, `weather_icon`, `high`, `low`, …; set your city in Wisp Hub › Settings),
  now playing (`title`, `artist`, `progress`, `position_text`, …), `volume`, `muted`, `disk:D`, `diskfree:D`.
- Formats: `{time:%A %#d %B}`, `{utc+9:%H:%M}`, `{until:2027-01-01}`.
- Click actions `media:playpause|next|previous` and `volume:mute|up|down`.

## `[skin]`

| Key | Default | Meaning |
|---|---|---|
| `name` | required | Unique name. Used to remember the position. |
| `width`, `height` | required | Size of the window. |
| `x`, `y` | `80` | Start position in screen pixels (only until you drag it). |
| `radius` | `0` | Corner rounding of the background. |
| `background` | `#00000000` | Background color. Transparent by default. |
| `layer` | `"desktop"` | `"desktop"` sits behind windows, `"top"` stays on top. |
| `click_through` | `false` | Clicks pass through to what is underneath (you can't drag it then). |

## Widgets

Each `[[widget]]` block draws one thing, in file order (later ones on top).

### `rect`
`x, y, w, h`, `color` (`#FFFFFF20`), `radius` (`0`), `on_click`.

### `text`
`x, y`, `text` (required), `w` (to the right edge), `h` (1.7 × size),
`font` (`"Segoe UI"`), `size` (`13`), `weight` (`light` / `normal` / `semibold` / `bold`),
`color` (`#FFFFFF`), `align` (`left` / `center` / `right`), `valign` (`top` / `middle`), `on_click`.

Put variables in braces: `text = "CPU {cpu}%  ·  {time}"`.

### `bar`
`x, y, w, h`, `value` (a numeric variable), `max` (`100`), `color`, `track` (`#FFFFFF20`),
`radius` (half the height).

### `ring`
`x, y, size`, `value`, `max` (`100`), `thickness` (`6`), `color`, `track`.
Fills clockwise from 12 o'clock.

### `graph`
`x, y, w, h`, `value`, `max` (`100`), `color` (the line), `fill` (optional area color),
`thickness` (`1.5`). One sample per second, one point every 2 px of width.
`max = 0` scales the graph to the highest value currently shown (handy for network speed).

### `image`
`x, y`, `path` (PNG, JPG, BMP, GIF or ICO, relative to the skins folder), `w`, `h` (the image's own
size if left out), `opacity` (`1`), `on_click`.

### Click actions
`on_click` runs when the widget is clicked (dragging still moves the widget). It takes a program,
file, folder or web address, e.g. `on_click = "taskmgr.exe"` or `on_click = "https://example.com"`.
Rainmeter's bracket syntax works too: `on_click = '["C:\Tools\app.exe" -arg][!Refresh]'`.

## Variables

| Name | Value | Type |
|---|---|---|
| `cpu` | Total CPU use, 0–100 | number |
| `ram` | Memory in use, 0–100 | number |
| `disk` | C: drive used, 0–100 (refreshed about once a minute) | number |
| `hour`, `min`, `sec` | Current time parts | number |
| `netdown`, `netup` | Network speed in bytes per second (text shows e.g. `1.2 MB/s`) | number |
| `battery` | Battery charge, 0–100 (0 on a PC without a battery) | number |
| `charging` | 1 while plugged in, else 0 | number |
| `time` | `HH:MM` | text |
| `date` | e.g. `Wed 2 Dec` | text |
| `uptime` | Time since Windows started, e.g. `3d 4h` | text |

Numbers can be used in `bar`, `ring` and `graph` and in text. `time`, `date` and `uptime` are text only.
Network and battery are only read while a loaded skin uses them.
For an analog-style seconds ring use `value = "sec"` with `max = 60`.

## How it stays light

- A widget is redrawn only when something it shows actually changes, and then only the changed
  area is repainted (a ticking CPU number repaints a few hundred pixels, not the whole widget).
- All skins share one sample per tick, no matter how many there are.
- If no skin uses `cpu`, `ram`, `sec`, network speed or a graph, Wisp wakes only every 10 seconds.
- **Automatic pause:** widgets behind a fullscreen app, game or video (or any window covering the
  whole monitor) stop updating until you can see them again. `layer = "top"` widgets hide during
  fullscreen games and presentations. While the screen is locked, nothing runs at all.
- Reloading waits on a Windows folder-change signal, so watching for edits costs nothing.

Measured with 10 widgets (2 Wisp + 8 Rainmeter illustro/Simplistic Clock skins) on a 150% screen:
about 0.37% of one CPU core with everything visible, about 0.05% while covered, 15–23 MB of memory.

For benchmarking, `WISP_NOPAUSE=1` keeps every widget live and `WISP_PROFILE=1` logs draw times
to `wisp.log`.

## Example

```toml
[skin]
name = "Mini"
width = 140
height = 44
radius = 12
background = "#000000A0"
layer = "top"

[[widget]]
type = "text"
x = 0
y = 0
w = 140
h = 44
text = "{time}  ·  {cpu}%"
size = 15
weight = "semibold"
align = "center"
valign = "middle"
```
