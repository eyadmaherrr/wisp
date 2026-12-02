# Rainmeter skins in Wisp

Wisp can run Rainmeter `.ini` skins directly from your Rainmeter Skins folder. You don't need
Rainmeter running, and Wisp never changes your skin files.

## Turning skins on

Right-click the Wisp tray icon (or any widget) → **Rainmeter skins** → pick a suite → tick a skin.
Untick it to remove it. As in Rainmeter, only one variant per folder is shown at a time (picking
`Disk › 2 Disks` replaces `Disk › 1 Disk`).

Wisp finds the Skins folder the way Rainmeter does: the `SkinPath` in
`%APPDATA%\Rainmeter\Rainmeter.ini`, else `Documents\Rainmeter\Skins`. Your choices are saved in
`%USERPROFILE%\Wisp\wisp.toml`, which you can also edit by hand:

```toml
[rainmeter]
# path = 'D:\My Skins'          # only if the folder isn't found automatically
skins = [
    'illustro\System\System.ini',
    'Simplistic Clock\Dark.ini',
]
```

Use single quotes so the backslashes don't need escaping.

Skins open where Rainmeter last had them (`WindowX`/`WindowY` in Rainmeter.ini, formulas included).
Once you drag one, Wisp remembers your position instead. Skins without a position are stacked
down the left side so they don't overlap.

Editing a skin's `.ini` in the Skins folder reloads it automatically, as in Wisp's own skins.
Anything Wisp can't do is listed under **Show skin problems** in the menu; the rest of that skin
still loads.

## What works

**Skin file:** UTF-16 and UTF-8 files, `[Variables]`, nested `#Variables#`, `@Include`, `MeterStyle`
(several, separated by `|`), `#@#`, `#CURRENTPATH#`, `#SKINSPATH#`, `#CRLF#`, `#SCREENAREAWIDTH#` and
the other screen and path variables, formulas in parentheses `(#W# / 2)`, relative positions
`10r` / `10R`, `[Measure]` section variables (`[M]`, `[&M]`, `[M:]`, `[M:2]`, `[M:%]`).

**[Rainmeter]:** `Update` (1 second or slower), `Background` with `BackgroundMode` 0/2/3 and
`BackgroundMargins`, `SolidColor`, `SkinWidth`/`SkinHeight`, skin-wide mouse actions.
Rainmeter.ini `AlwaysOnTop` and `ClickThrough` are honoured.

**Measures:** CPU, PhysicalMemory, Memory/SwapMemory, FreeDiskSpace (any drive, `Total`),
NetIn/NetOut/NetTotal (with or without `NetInSpeed`), Time (strftime `Format`), Uptime, Calc
(full formula language: `+ - * / % ^`, comparisons, `? :`, `&&`/`||`, abs, round, min, max, clamp,
sin, cos, atan2, sqrt, PI…), String, Loop, RecycleManager, PowerPlugin (Percent, ACLine, Status),
UsageMonitor (CPU), SysInfo (computer and user name).
Options: `UpdateDivider`, `MinValue`/`MaxValue`, `InvertMeasure`, `Substitute`, `Disabled`.

**Meters:** String (fonts, size, bold/italic, alignment incl. vertical, `StringCase`, shadow and
border effects, `ClipString` with wrapping, `%1`…`%9`, `NumOfDecimals`, `AutoScale`, `Percentual`,
`Scale`, `Prefix`/`Postfix`), Bar (horizontal/vertical, `Flip`), Image (`ImageName`, `ImagePath`,
`ImageAlpha`, `ImageCrop`, `ScaleMargins`, `SolidColor`), Roundline (solid arcs and clock hands),
Histogram, Line (several lines), Shape (Rectangle with rounded corners, Ellipse, Line, with Fill
and Stroke), Button (`ButtonImage`, `ButtonCommand`). `SolidColor` backgrounds and `Hidden` on any meter.

**Mouse actions:** `LeftMouseUpAction` / `RightMouseUpAction` (and the MouseDown forms) with
`["program" args]`, `["C:\"]`, `[https://…]`, `[!Refresh]`, `[!Execute …]`, and
`[!CommandMeasure <RecycleManager> "OpenBin" / "EmptyBin" / "EmptyBinSilent"]`.
"EmptyBin" shows Windows' own confirmation dialog. Dragging a clickable meter still moves the skin.

## Not supported yet

- **Lua scripts** (`Measure=Script`) and **third-party plugins** (WebParser, InputText, NowPlaying,
  AudioLevel…). These measures show empty text; a `Substitute` like `"":"N/A"` still applies.
- **IfCondition / IfAbove / IfBelow / IfMatch** actions.
- Most other bangs: `!SetVariable`, `!ShowMeter`, `!HideMeter`, `!UpdateMeter`, `!SetOption`,
  `!ToggleConfig`, `!WriteKeyValue`… They are logged when clicked.
- Rotator and Bitmap meters, `BarImage`, `InlineSetting`, `Angle`, `ToolTipText`,
  `RegExpSubstitute`, `DynamicWindowSize`, mouse-over actions, Shape `Path`/`Arc`/`Curve`/`Combine`.
- `Update` faster than 1000 ms runs at once per second.
- Per-core CPU (`Processor=1`…) shows the total.

## Differences you may notice

- Skins are scaled for high-DPI screens (Rainmeter draws them at raw pixel size), so they look
  the same size as on a 100% screen.
- Text is drawn with DirectWrite, so it can be a pixel or two wider or narrower than in Rainmeter.
- A String meter without `W` keeps the size it had when the skin loaded for layout purposes; the
  text itself can still grow (for example a clock) and is drawn in full.
