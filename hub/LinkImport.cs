// "Add to Wisp" from the website: wisp://add?toml=<base64url of the skin file>.
// Windows starts WispHub.exe with the link; this asks you, then saves the widget into your skins folder.
using System;
using System.IO;
using System.Linq;
using System.Text;
using System.Text.RegularExpressions;
using System.Windows;

namespace WispHub
{
    static class LinkImport
    {
        public static void Run(string url)
        {
            const string title = "Add widget to Wisp";
            string text;
            try { text = Decode(url); }
            catch (Exception e)
            {
                MessageBox.Show("This link doesn't contain a Wisp widget.\n\n" + e.Message, title, MessageBoxButton.OK, MessageBoxImage.Warning);
                return;
            }

            var doc = Toml.Parse(text);
            var name = Toml.Get(doc, "skin", "name") as string;
            var w = Toml.Get(doc, "skin", "width");
            var h = Toml.Get(doc, "skin", "height");
            if (string.IsNullOrWhiteSpace(name) || !(w is long) || !(h is long))
            {
                MessageBox.Show("This link's widget is missing its name or size, so Wisp can't use it.", title, MessageBoxButton.OK, MessageBoxImage.Warning);
                return;
            }

            // A web page must never sneak in a widget that runs programs when clicked. Media and volume
            // controls are harmless and kept; anything else is shown to you, and you decide.
            var clicks = new Regex(@"(?m)^[ \t]*on_click[ \t]*=[ \t]*(?<v>.*)$");
            var risky = clicks.Matches(text).Cast<Match>()
                .Select(m => m.Groups["v"].Value.Trim().Trim('\'', '"'))
                .Where(v => !Regex.IsMatch(v, @"^(media|volume):", RegexOptions.IgnoreCase))
                .Distinct().ToList();

            var msg = "Add \"" + name + "\" (" + w + " × " + h + ") to your desktop?\n\nIt came from a link in your browser.";
            if (risky.Count == 0)
            {
                if (MessageBox.Show(msg, title, MessageBoxButton.YesNo, MessageBoxImage.Question) != MessageBoxResult.Yes) return;
            }
            else
            {
                msg += "\n\nClicking it would open:\n" + string.Join("\n", risky.Take(8).Select(r => "  •  " + (r.Length > 90 ? r.Substring(0, 90) + "…" : r)))
                    + (risky.Count > 8 ? "\n  •  …and " + (risky.Count - 8) + " more" : "")
                    + "\n\nKeep these click actions?\nYes = keep them   ·   No = add the widget without them   ·   Cancel = don't add it";
                var answer = MessageBox.Show(msg, title, MessageBoxButton.YesNoCancel, MessageBoxImage.Warning, MessageBoxResult.No);
                if (answer == MessageBoxResult.Cancel || answer == MessageBoxResult.None) return;
                if (answer == MessageBoxResult.No)
                    text = clicks.Replace(text, m => Regex.IsMatch(m.Groups["v"].Value.Trim().Trim('\'', '"'), @"^(media|volume):", RegexOptions.IgnoreCase) ? m.Value : "");
            }

            Directory.CreateDirectory(Wisp.SkinsDir);
            var path = PathFor(name);
            File.WriteAllText(path, text, new UTF8Encoding(false));

            // If a file with this name was switched off earlier, switch it back on.
            var cfg = Config.Load();
            var file = Path.GetFileName(path);
            if (cfg.Disabled.RemoveAll(d => d.Equals(file, StringComparison.OrdinalIgnoreCase)) > 0) cfg.Save();

            bool running = Wisp.Status().Running;
            if (!running) running = Wisp.Start();
            else Wisp.Send(Wisp.CmdReload);
            MessageBox.Show(running
                ? "\"" + name + "\" is on your desktop. Drag it where you like.\n\nFind it in Wisp Hub › Widgets."
                : "Saved to " + path + ".\n\nStart Wisp to see it.", title, MessageBoxButton.OK, MessageBoxImage.Information);
        }

        static string Decode(string url)
        {
            int q = url.IndexOf('?');
            if (q < 0) throw new FormatException("No widget data.");
            string data = null;
            foreach (var part in url.Substring(q + 1).Split('&'))
                if (part.StartsWith("toml=", StringComparison.OrdinalIgnoreCase)) data = Uri.UnescapeDataString(part.Substring(5));
            if (string.IsNullOrEmpty(data)) throw new FormatException("No widget data.");
            if (data.Length > 200000) throw new FormatException("The widget is too large.");
            var b64 = data.Replace('-', '+').Replace('_', '/');
            b64 = b64.PadRight(b64.Length + (4 - b64.Length % 4) % 4, '=');
            var text = new UTF8Encoding(false, true).GetString(Convert.FromBase64String(b64));
            if (text.IndexOf("[skin]", StringComparison.Ordinal) < 0) throw new FormatException("No [skin] section.");
            return text;
        }

        /// skins\<name>.toml. Re-adding a widget with the same name updates it instead of making a copy.
        static string PathFor(string name)
        {
            var slug = new string(name.ToLowerInvariant().Select(c => char.IsLetterOrDigit(c) ? c : '-').ToArray()).Trim('-');
            while (slug.Contains("--")) slug = slug.Replace("--", "-");
            if (slug.Length == 0) slug = "widget";
            if (slug.Length > 60) slug = slug.Substring(0, 60);
            for (int n = 1; ; n++)
            {
                var p = Path.Combine(Wisp.SkinsDir, (n == 1 ? slug : slug + "-" + n) + ".toml");
                if (!File.Exists(p)) return p;
                try
                {
                    var existing = Toml.Get(Toml.Parse(File.ReadAllText(p)), "skin", "name") as string;
                    if (string.Equals(existing, name, StringComparison.Ordinal)) return p;
                }
                catch { }
            }
        }
    }
}
