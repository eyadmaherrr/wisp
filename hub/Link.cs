// Everything the Hub knows about Wisp: its files, its settings, and talking to the running wisp.exe.
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Text;
using Microsoft.Win32;

namespace WispHub
{
    /// wisp.toml, shared with wisp.exe (which also edits it from its tray menu).
    class Config
    {
        public List<string> Disabled = new List<string>();
        public bool PauseFullscreen = true;
        public string RmPath;
        public List<string> RmSkins = new List<string>();
        public double? WeatherLat, WeatherLon;
        public string WeatherPlace;
        public bool Fahrenheit;

        static double? Num(object v)
        {
            if (v is double) return (double)v;
            if (v is long) return (long)v;
            return null;
        }

        public static Config Load()
        {
            var c = new Config();
            if (!File.Exists(Wisp.ConfigPath)) return c;
            try
            {
                var doc = Toml.Parse(File.ReadAllText(Wisp.ConfigPath));
                c.Disabled = Toml.Strings(Toml.Get(doc, "wisp", "disabled"));
                var p = Toml.Get(doc, "wisp", "pause_fullscreen");
                if (p is bool) c.PauseFullscreen = (bool)p;
                c.RmPath = Toml.Get(doc, "rainmeter", "path") as string;
                c.RmSkins = Toml.Strings(Toml.Get(doc, "rainmeter", "skins"));
                c.WeatherLat = Num(Toml.Get(doc, "weather", "latitude"));
                c.WeatherLon = Num(Toml.Get(doc, "weather", "longitude"));
                c.WeatherPlace = Toml.Get(doc, "weather", "place") as string;
                c.Fahrenheit = string.Equals(Toml.Get(doc, "weather", "units") as string, "f", StringComparison.OrdinalIgnoreCase);
            }
            catch { }
            return c;
        }

        public void Save()
        {
            var sb = new StringBuilder();
            sb.Append("# Wisp settings. Wisp Hub and the Wisp tray menu both edit this file.\n\n");
            sb.Append("[wisp]\n");
            sb.Append("disabled = ").Append(Toml.StrArray(Disabled)).Append("\n");
            sb.Append("pause_fullscreen = ").Append(PauseFullscreen ? "true" : "false").Append("\n\n");
            sb.Append("[rainmeter]\n");
            if (!string.IsNullOrEmpty(RmPath)) sb.Append("path = ").Append(Toml.Str(RmPath)).Append("\n");
            sb.Append("skins = ").Append(Toml.StrArray(RmSkins)).Append("\n");
            if (WeatherLat.HasValue && WeatherLon.HasValue)
            {
                var inv = System.Globalization.CultureInfo.InvariantCulture;
                sb.Append("\n[weather]\n");
                sb.Append("latitude = ").Append(WeatherLat.Value.ToString("0.####", inv)).Append("\n");
                sb.Append("longitude = ").Append(WeatherLon.Value.ToString("0.####", inv)).Append("\n");
                if (!string.IsNullOrEmpty(WeatherPlace)) sb.Append("place = ").Append(Toml.Str(WeatherPlace)).Append("\n");
                sb.Append("units = ").Append(Fahrenheit ? "'f'" : "'c'").Append("\n");
            }
            Directory.CreateDirectory(Wisp.DataDir);
            File.WriteAllText(Wisp.ConfigPath, sb.ToString(), new UTF8Encoding(false));
        }
    }

    struct WispStatus
    {
        public bool Running, Hidden, Paused;
        public int Widgets;
    }

    static class Wisp
    {
        public const string Version = "0.2.0";
        /// The Wisp website: guides and the widget builder.
        public const string Site = "https://wisp-widgets.vercel.app";
        const uint WM_COMMAND = 0x0111, WM_COPYDATA = 0x004A, WM_STATUS = 0x8000 + 3;
        public const int CmdReload = 1, CmdQuit = 3, CmdToggle = 4, CmdShow = 6;
        const string RunKey = @"Software\Microsoft\Windows\CurrentVersion\Run";

        public static readonly string DataDir = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.UserProfile), "Wisp");
        public static string SkinsDir { get { return Path.Combine(DataDir, "skins"); } }
        public static string ConfigPath { get { return Path.Combine(DataDir, "wisp.toml"); } }
        public static string LogPath { get { return Path.Combine(DataDir, "wisp.log"); } }
        public static readonly string AppDir = AppDomain.CurrentDomain.BaseDirectory.TrimEnd('\\');

        [StructLayout(LayoutKind.Sequential)]
        struct COPYDATASTRUCT { public IntPtr dwData; public int cbData; public IntPtr lpData; }

        [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindow(string cls, string title);
        [DllImport("user32.dll")] static extern bool PostMessage(IntPtr h, uint msg, IntPtr w, IntPtr l);
        [DllImport("user32.dll")] static extern IntPtr SendMessageTimeout(IntPtr h, uint msg, IntPtr w, IntPtr l, uint flags, uint timeout, out IntPtr result);
        [DllImport("user32.dll")] static extern IntPtr SendMessageTimeout(IntPtr h, uint msg, IntPtr w, ref COPYDATASTRUCT l, uint flags, uint timeout, out IntPtr result);

        static IntPtr Core() { return FindWindow("WispCore", "Wisp"); }

        /// wisp.exe next to the Hub (installed copy), else the one Windows starts at sign-in.
        public static string ExePath
        {
            get
            {
                var local = Path.Combine(AppDir, "wisp.exe");
                if (File.Exists(local)) return local;
                var run = RunValue();
                return run != null && File.Exists(run) ? run : null;
            }
        }

        static string RunValue()
        {
            using (var k = Registry.CurrentUser.OpenSubKey(RunKey))
            {
                var v = k == null ? null : k.GetValue("Wisp") as string;
                return v == null ? null : v.Trim().Trim('"');
            }
        }

        public static bool Autostart
        {
            get { return RunValue() != null; }
            set
            {
                using (var k = Registry.CurrentUser.CreateSubKey(RunKey))
                {
                    if (value && ExePath != null) k.SetValue("Wisp", "\"" + ExePath + "\"");
                    else k.DeleteValue("Wisp", false);
                }
            }
        }

        public static WispStatus Status()
        {
            var s = new WispStatus();
            var core = Core();
            if (core == IntPtr.Zero) return s;
            IntPtr r;
            // SMTO_ABORTIFHUNG: never let a stuck Wisp freeze the Hub.
            if (SendMessageTimeout(core, WM_STATUS, IntPtr.Zero, IntPtr.Zero, 0x0002, 500, out r) == IntPtr.Zero) return s;
            long v = r.ToInt64();
            s.Running = true;
            s.Widgets = (int)(v & 0xFFFF);
            s.Hidden = (v & (1 << 16)) != 0;
            s.Paused = (v & (1 << 17)) != 0;
            return s;
        }

        public static void Send(int cmd)
        {
            var core = Core();
            if (core != IntPtr.Zero) PostMessage(core, WM_COMMAND, new IntPtr(cmd), IntPtr.Zero);
        }

        /// Forget where a widget was dragged so it goes back to its default place.
        public static bool ResetPosition(string name)
        {
            var core = Core();
            if (core == IntPtr.Zero) return false;
            var mem = Marshal.StringToHGlobalUni(name);
            try
            {
                var cds = new COPYDATASTRUCT { dwData = new IntPtr(1), cbData = name.Length * 2, lpData = mem };
                IntPtr r;
                SendMessageTimeout(core, WM_COPYDATA, IntPtr.Zero, ref cds, 0x0002, 1000, out r);
                return r != IntPtr.Zero;
            }
            finally { Marshal.FreeHGlobal(mem); }
        }

        public static bool Start()
        {
            var exe = ExePath;
            if (exe == null) return false;
            Process.Start(new ProcessStartInfo(exe) { WorkingDirectory = Path.GetDirectoryName(exe) });
            return true;
        }

        public static void Open(string path)
        {
            try { Process.Start(new ProcessStartInfo(path) { UseShellExecute = true }); } catch { }
        }

        public static void Edit(string file)
        {
            try { Process.Start("notepad.exe", "\"" + file + "\""); } catch { }
        }

        /// Lines from wisp.log: problems found while loading skins.
        public static List<string> Problems()
        {
            try
            {
                return File.Exists(LogPath)
                    ? File.ReadAllLines(LogPath).Where(l => l.Trim().Length > 0 && !l.StartsWith("profile ")).ToList()
                    : new List<string>();
            }
            catch { return new List<string>(); }
        }

        /// Open a page of the Wisp website, e.g. Web("/docs/skins").
        public static void Web(string path) { Open(Site + path); }
    }

    /// CPU and memory of the running wisp.exe, sampled by the Hub's 1-second timer.
    class Usage
    {
        TimeSpan lastCpu;
        DateTime lastAt;
        int lastPid;
        public double CpuPercent;
        public double MemoryMb;

        public bool Sample()
        {
            var p = Process.GetProcessesByName("wisp").FirstOrDefault();
            if (p == null) { lastPid = 0; return false; }
            using (p)
            {
                var now = DateTime.UtcNow;
                var cpu = p.TotalProcessorTime;
                if (p.Id == lastPid)
                {
                    double wall = (now - lastAt).TotalMilliseconds;
                    // Same scale as Task Manager: share of the whole machine.
                    if (wall > 0) CpuPercent = (cpu - lastCpu).TotalMilliseconds / wall / Environment.ProcessorCount * 100;
                }
                else CpuPercent = 0;
                lastPid = p.Id;
                lastCpu = cpu;
                lastAt = now;
                MemoryMb = p.PrivateMemorySize64 / 1048576.0;
            }
            return true;
        }
    }

    class WispSkin
    {
        public string File, Name;
        public int Width, Height;
        public bool Valid;
    }

    class RmSkin
    {
        public string Rel;           // illustro\System\System.ini
        public string Config;        // illustro\System
        public string Suite;         // illustro
        public string Variant;       // System
        public string Information, Author;
    }

    static class Skins
    {
        public static List<WispSkin> ListWisp()
        {
            var list = new List<WispSkin>();
            if (!Directory.Exists(Wisp.SkinsDir)) return list;
            foreach (var f in Directory.GetFiles(Wisp.SkinsDir, "*.toml").OrderBy(f => f, StringComparer.OrdinalIgnoreCase))
            {
                var s = new WispSkin { File = f, Name = Path.GetFileNameWithoutExtension(f) };
                try
                {
                    var doc = Toml.Parse(System.IO.File.ReadAllText(f));
                    var n = Toml.Get(doc, "skin", "name") as string;
                    if (n != null) { s.Name = n; s.Valid = true; }
                    var w = Toml.Get(doc, "skin", "width");
                    var h = Toml.Get(doc, "skin", "height");
                    if (w is long) s.Width = (int)(long)w;
                    if (h is long) s.Height = (int)(long)h;
                }
                catch { }
                list.Add(s);
            }
            return list;
        }

        static string Documents { get { return Environment.GetFolderPath(Environment.SpecialFolder.MyDocuments); } }

        /// Same search order as wisp.exe: Hub setting, Rainmeter.ini SkinPath, Documents\Rainmeter\Skins.
        public static string RainmeterRoot(Config c)
        {
            if (!string.IsNullOrEmpty(c.RmPath) && Directory.Exists(c.RmPath)) return c.RmPath;
            var ini = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), "Rainmeter", "Rainmeter.ini");
            if (File.Exists(ini))
            {
                var sp = IniValue(ini, "Rainmeter", "SkinPath");
                if (!string.IsNullOrEmpty(sp) && Directory.Exists(sp)) return sp.TrimEnd('\\');
            }
            var d = Path.Combine(Documents, "Rainmeter", "Skins");
            return Directory.Exists(d) ? d : null;
        }

        public static string DefaultRainmeterRoot { get { return Path.Combine(Documents, "Rainmeter", "Skins"); } }

        public static string IniValue(string path, string section, string key)
        {
            try
            {
                string cur = null;
                foreach (var raw in File.ReadAllLines(path))
                {
                    var line = raw.Trim();
                    if (line.StartsWith("[") && line.EndsWith("]")) { cur = line.Substring(1, line.Length - 2).Trim(); continue; }
                    if (cur == null || !cur.Equals(section, StringComparison.OrdinalIgnoreCase)) continue;
                    int eq = line.IndexOf('=');
                    if (eq > 0 && line.Substring(0, eq).Trim().Equals(key, StringComparison.OrdinalIgnoreCase))
                        return line.Substring(eq + 1).Trim().Trim('"');
                }
            }
            catch { }
            return null;
        }

        public static List<RmSkin> ListRainmeter(string root)
        {
            var list = new List<RmSkin>();
            if (root == null) return list;
            Walk(root, root, 0, list);
            return list;
        }

        static void Walk(string dir, string root, int depth, List<RmSkin> list)
        {
            if (depth > 6) return;
            string[] files, dirs;
            try { files = Directory.GetFiles(dir, "*.ini"); dirs = Directory.GetDirectories(dir); }
            catch { return; }
            if (depth > 0)
            {
                foreach (var f in files.OrderBy(x => x, StringComparer.OrdinalIgnoreCase))
                {
                    var rel = f.Substring(root.Length).TrimStart('\\');
                    var config = Path.GetDirectoryName(rel);
                    list.Add(new RmSkin
                    {
                        Rel = rel, Config = config,
                        Suite = rel.Split('\\')[0],
                        Variant = Path.GetFileNameWithoutExtension(f),
                        Information = IniValue(f, "Metadata", "Information"),
                        Author = IniValue(f, "Metadata", "Author") ?? IniValue(f, "Rainmeter", "Author"),
                    });
                }
            }
            foreach (var d in dirs.OrderBy(x => x, StringComparer.OrdinalIgnoreCase))
                if (!Path.GetFileName(d).StartsWith("@")) Walk(d, root, depth + 1, list);
        }
    }
}
