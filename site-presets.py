"""Generates the website's widget library: site/library/<id>.toml and site/library/index.json.
Run after editing a preset:  python site-presets.py"""
import json
import os

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "site", "presets")
PANEL = '#121420D1'

def skin(name, w, h, bg=PANEL, radius=16, layer=None):
    s = f'[skin]\nname = "{name}"\nwidth = {w}\nheight = {h}\n'
    if radius: s += f'radius = {radius}\n'
    if bg: s += f'background = "{bg}"\n'
    if layer: s += f'layer = "{layer}"\n'
    return s

def widget(type_, **kv):
    out = f'\n[[widget]]\ntype = "{type_}"\n'
    for k, v in kv.items():
        if isinstance(v, bool): out += f'{k} = {"true" if v else "false"}\n'
        elif isinstance(v, (int, float)): out += f'{k} = {v}\n'
        elif "\n" in v: out += f'{k} = "' + v.replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n") + '"\n'
        elif "\\" in v or '"' in v: out += f"{k} = '{v}'\n"
        else: out += f'{k} = "{v}"\n'
    return out

P = []
def preset(id_, name, category, description, toml):
    P.append({"id": id_, "name": name, "category": category, "description": description})
    with open(os.path.join(OUT, id_ + ".toml"), "w", encoding="utf-8", newline="\n") as f:
        f.write(f"# {name} - from the Wisp widget library\n" + toml)

os.makedirs(OUT, exist_ok=True)

# ------------------------------------------------------------------ clocks
preset("analog-clock", "Analog clock", "Clocks", "A clean analog clock with smooth hour and minute hands and a red second hand.",
    skin("Analog clock", 160, 160, bg="#121420D1", radius=80)
    + widget("ring", x=8, y=8, size=144, value="sec", max=60, thickness=2, color="#FFFFFF30", track="#FFFFFF10")
    + widget("hand", x=8, y=8, size=144, value="clockh", max=12, length=0.5, width=5)
    + widget("hand", x=8, y=8, size=144, value="clockm", length=0.78, width=3.5)
    + widget("hand", x=8, y=8, size=144, value="sec", length=0.86, tail=0.2, width=1.5, color="#FF5F57")
    + widget("rect", x=76, y=76, w=8, h=8, radius=4, color="#FFFFFF"))

preset("big-clock", "Big clock", "Clocks", "Large light clock and date that sit straight on your wallpaper.",
    skin("Big clock", 300, 110, bg=None, radius=0)
    + widget("text", x=0, y=0, w=300, h=80, text="{time}", font="Segoe UI Variable Display", size=64, weight="light", align="center")
    + widget("text", x=0, y=78, w=300, text="{time:%A, %#d %B}", size=15, color="#FFFFFFB0", align="center"))

preset("world-clocks", "World clocks", "Clocks", "Three time zones at a glance. Change the UTC offsets in the builder.",
    skin("World clocks", 300, 92)
    + widget("text", x=16, y=12, w=84, text="London", size=11, color="#FFFFFF90", align="center")
    + widget("text", x=16, y=30, w=84, text="{utc+0:%H:%M}", size=22, weight="semibold", align="center")
    + widget("text", x=108, y=12, w=84, text="Dubai", size=11, color="#FFFFFF90", align="center")
    + widget("text", x=108, y=30, w=84, text="{utc+4:%H:%M}", size=22, weight="semibold", align="center")
    + widget("text", x=200, y=12, w=84, text="Tokyo", size=11, color="#FFFFFF90", align="center")
    + widget("text", x=200, y=30, w=84, text="{utc+9:%H:%M}", size=22, weight="semibold", align="center")
    + widget("text", x=16, y=64, w=268, text="{time:%A %#d %B} · local {time}", size=11, color="#FFFFFF70", align="center"))

preset("seconds-ring", "Seconds ring", "Clocks", "Time and date inside a ring that fills every minute.",
    skin("Seconds", 140, 140, bg=None, radius=0)
    + widget("ring", x=10, y=10, size=120, value="sec", max=60, thickness=5, color="#A68CFF", track="#FFFFFF18")
    + widget("text", x=10, y=34, w=120, h=50, text="{time}", size=28, weight="semibold", align="center", valign="middle")
    + widget("text", x=10, y=80, w=120, text="{date}", size=12, color="#FFFFFF99", align="center"))

preset("pill", "Minimal pill", "Clocks", "A tiny always-on-top pill with the time and CPU.",
    skin("Mini", 140, 44, bg="#000000A0", radius=12, layer="top")
    + widget("text", x=0, y=0, w=140, h=44, text="{time}  ·  {cpu}%", size=15, weight="semibold", align="center", valign="middle"))

# ------------------------------------------------------------------ system
preset("clock-system", "Clock + CPU/RAM", "System", "The time with live CPU and memory bars. Wisp's default widget.",
    skin("Clock", 260, 120)
    + widget("text", x=18, y=10, w=230, h=36, text="{time}", font="Segoe UI Semibold", size=26)
    + widget("text", x=18, y=56, text="CPU")
    + widget("bar", x=70, y=62, w=130, h=6, value="cpu", color="#66BFFF")
    + widget("text", x=208, y=56, w=42, text="{cpu}%", align="right")
    + widget("text", x=18, y=82, text="RAM")
    + widget("bar", x=70, y=88, w=130, h=6, value="ram", color="#A68CFF")
    + widget("text", x=208, y=82, w=42, text="{ram}%", align="right"))

preset("rings", "CPU & RAM rings", "System", "Two rings and a CPU history graph.",
    skin("Rings", 260, 190)
    + widget("ring", x=35, y=14, size=80, value="cpu", thickness=8, color="#66BFFF")
    + widget("text", x=35, y=14, w=80, h=80, text="{cpu}%", size=16, weight="semibold", align="center", valign="middle")
    + widget("ring", x=145, y=14, size=80, value="ram", thickness=8, color="#A68CFF")
    + widget("text", x=145, y=14, w=80, h=80, text="{ram}%", size=16, weight="semibold", align="center", valign="middle")
    + widget("text", x=18, y=102, w=112, text="CPU history", size=11, color="#FFFFFF99")
    + widget("text", x=130, y=102, w=112, text="{date}", size=11, color="#FFFFFF99", align="right")
    + widget("graph", x=18, y=124, w=224, h=50, value="cpu", color="#66BFFF", fill="#66BFFF30"))

preset("drives", "Drives", "System", "Used space on C: and D: with free space. Change the drive letters in the builder.",
    skin("Drives", 240, 104)
    + widget("text", x=16, y=12, text="C:", size=13, weight="semibold")
    + widget("text", x=16, y=12, w=208, text="{diskfree:C}", size=11, color="#FFFFFF90", align="right")
    + widget("bar", x=16, y=34, w=208, h=7, value="disk:C", color="#66BFFF")
    + widget("text", x=16, y=54, text="D:", size=13, weight="semibold")
    + widget("text", x=16, y=54, w=208, text="{diskfree:D}", size=11, color="#FFFFFF90", align="right")
    + widget("bar", x=16, y=76, w=208, h=7, value="disk:D", color="#A68CFF"))

preset("network", "Network speed", "System", "Download and upload speed with a self-scaling graph.",
    skin("Network", 220, 92, bg="#0E0F17C8", radius=14)
    + widget("text", x=14, y=10, text="↓ {netdown}", weight="semibold", color="#66BFFF")
    + widget("text", x=14, y=10, w=192, text="↑ {netup}", color="#A68CFF", align="right")
    + widget("graph", x=14, y=38, w=192, h=40, value="netdown", max=0, color="#66BFFF", fill="#66BFFF26"))

preset("battery", "Battery", "System", "Battery level with uptime underneath.",
    skin("Battery", 200, 64, radius=14)
    + widget("rect", x=14, y=18, w=62, h=28, color="#FFFFFF22", radius=7)
    + widget("bar", x=17, y=21, w=56, h=22, value="battery", color="#3DD68C", track="#00000000", radius=5)
    + widget("rect", x=77, y=26, w=4, h=12, color="#FFFFFF33", radius=2)
    + widget("text", x=92, y=12, text="{battery}%", size=20, weight="semibold")
    + widget("text", x=93, y=38, text="Up {uptime}", size=11, color="#FFFFFF90"))

# ----------------------------------------------------------------- weather
preset("weather", "Weather", "Weather", "Current conditions, temperature and today's high and low. Set your city in Wisp Hub › Settings.",
    skin("Weather", 240, 110)
    + widget("text", x=16, y=10, text="{weather_icon}", size=40)
    + widget("text", x=76, y=12, text="{temp}", size=34, weight="semibold")
    + widget("text", x=76, y=56, w=150, text="{weather}", size=13, color="#FFFFFFCC")
    + widget("text", x=16, y=82, w=208, text="{place} · H {high}  L {low}", size=11, color="#FFFFFF80"))

preset("forecast", "Weather + tomorrow", "Weather", "Today and tomorrow side by side, with rain chance and wind.",
    skin("Forecast", 300, 120)
    + widget("text", x=16, y=12, text="{place}", size=12, color="#FFFFFF90")
    + widget("text", x=16, y=32, text="{weather_icon} {temp}", size=30, weight="semibold")
    + widget("text", x=16, y=76, w=150, text="{weather} · {rain} rain", size=11, color="#FFFFFFB0")
    + widget("text", x=16, y=94, w=150, text="H {high}  L {low} · {wind}", size=11, color="#FFFFFF80")
    + widget("rect", x=180, y=14, w=1, h=92, color="#FFFFFF18")
    + widget("text", x=196, y=12, w=90, text="{day2}", size=12, color="#FFFFFF90", align="center")
    + widget("text", x=196, y=32, w=90, text="{weather_icon2}", size=30, align="center")
    + widget("text", x=196, y=80, w=90, text="{high2} / {low2}", size=13, weight="semibold", align="center"))

# ------------------------------------------------------------------- media
preset("now-playing", "Now playing", "Media", "What's playing in Spotify, your browser or any media app, with a progress bar and controls.",
    skin("Now playing", 300, 112)
    + widget("text", x=16, y=12, w=268, text="{title}", size=15, weight="semibold")
    + widget("text", x=16, y=36, w=268, text="{artist}", size=12, color="#FFFFFFA0")
    + widget("bar", x=16, y=64, w=268, h=4, value="progress", color="#A68CFF")
    + widget("text", x=16, y=72, text="{position_text}", size=10, color="#FFFFFF80")
    + widget("text", x=16, y=72, w=268, text="{duration_text}", size=10, color="#FFFFFF80", align="right")
    + widget("text", x=96, y=78, w=36, h=28, text="", font="Segoe MDL2 Assets", size=14, align="center", valign="middle", on_click="media:previous")
    + widget("text", x=132, y=78, w=36, h=28, text="", font="Segoe MDL2 Assets", size=16, align="center", valign="middle", on_click="media:playpause")
    + widget("text", x=168, y=78, w=36, h=28, text="", font="Segoe MDL2 Assets", size=14, align="center", valign="middle", on_click="media:next"))

preset("visualizer", "Audio visualizer", "Media", "Spectrum bars that move with whatever your PC is playing. Idle when it's quiet.",
    skin("Visualizer", 360, 110, bg=None, radius=0)
    + widget("visualizer", x=0, y=0, w=360, h=80, bars=48, color="#66BFFFDD", gap=2, radius=2)
    + widget("text", x=0, y=86, w=360, text="{title} — {artist}", size=12, color="#FFFFFFB0", align="center"))

preset("visualizer-mirror", "Mirrored visualizer", "Media", "A centred, mirrored spectrum in violet.",
    skin("Mirrored visualizer", 320, 90, bg="#0E0F17B0", radius=16)
    + widget("visualizer", x=14, y=10, w=292, h=70, bars=40, color="#A68CFF", gap=3, radius=3, mirror=True))

preset("volume", "Volume", "Media", "System volume as a ring. Click to mute.",
    skin("Volume", 120, 120, bg=None, radius=0)
    + widget("ring", x=10, y=10, size=100, value="volume", thickness=6, color="#3DD68C")
    + widget("text", x=10, y=30, w=100, h=40, text="{volume}%", size=22, weight="semibold", align="center", valign="middle", on_click="volume:mute")
    + widget("text", x=10, y=66, w=100, text="{muted}", size=11, color="#FF5F57", align="center"))

# ------------------------------------------------------------ productivity
preset("calendar", "Calendar", "Productivity", "This month with today highlighted.",
    skin("Calendar", 260, 230)
    + widget("text", x=16, y=12, w=228, text="{time:%B %Y}", size=16, weight="semibold")
    + widget("calendar", x=12, y=44, w=236, h=176))

preset("countdown", "Countdown", "Productivity", "Days until a date you choose. Edit the date in the builder.",
    skin("Countdown", 220, 90)
    + widget("text", x=16, y=12, w=188, text="New Year", size=12, color="#FFFFFF90")
    + widget("text", x=16, y=32, w=188, text="{until:2027-01-01}", size=28, weight="semibold"))

preset("sticky-note", "Sticky note", "Productivity", "A note for your desktop. Edit the text in the builder.",
    skin("Note", 220, 170, bg="#FFE58AF0", radius=10)
    + widget("text", x=16, y=14, w=188, h=140, wrap=True, text="Remember:\n• Water the plants\n• Call mum on Sunday\n• Back up the photos", size=14, color="#3A3214"))

# --------------------------------------------------------------- launchers
apps = [("File Explorer", r"C:\Windows\explorer.exe", "explorer.exe"),
        ("Notepad", r"C:\Windows\System32\notepad.exe", "notepad.exe"),
        ("Calculator", r"C:\Windows\System32\calc.exe", "calc.exe"),
        ("Task Manager", r"C:\Windows\System32\Taskmgr.exe", "taskmgr.exe"),
        ("Settings", r"C:\Windows\ImmersiveControlPanel\SystemSettings.exe", "ms-settings:")]
t = skin("Launcher", 20 + 64 * len(apps), 88)
for i, (label, icon, run) in enumerate(apps):
    x = 14 + i * 64
    t += widget("image", x=x + 8, y=12, w=40, h=40, path=icon, on_click=run)
    t += widget("text", x=x - 2, y=58, w=60, text=label, size=10, color="#FFFFFFB0", align="center")
preset("launcher", "App launcher", "Launchers", "One-click shortcuts with real app icons. Change the apps in the builder.", t)

with open(os.path.join(OUT, "index.json"), "w", encoding="utf-8", newline="\n") as f:
    json.dump(P, f, indent=2, ensure_ascii=False)
print(f"{len(P)} presets written to {OUT}")
