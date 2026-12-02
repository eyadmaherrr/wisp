// Installs a Rainmeter .rmskin package (a zip with a small footer) into the Rainmeter Skins folder.
using System;
using System.Collections.Generic;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Text;

namespace WispHub
{
    class RmskinPackage
    {
        public string Name, Author, Version;
        public List<string> Suites = new List<string>();
        public bool HasPlugins, HasLayouts;
        byte[] zip;
        int zipLength;

        public static RmskinPackage Open(string file)
        {
            var all = File.ReadAllBytes(file);
            int len = all.Length;
            // Footer: 8-byte zip size, 1 flag byte, "RMSKIN\0".
            if (len > 16 && Encoding.ASCII.GetString(all, len - 7, 6) == "RMSKIN")
            {
                long size = BitConverter.ToInt64(all, len - 16);
                if (size > 0 && size <= len - 16) len = (int)size;
            }
            var p = new RmskinPackage { zip = all, zipLength = len };
            using (var a = p.Archive())
            {
                foreach (var e in a.Entries)
                {
                    var parts = e.FullName.Replace('\\', '/').Split('/');
                    if (parts.Length >= 3 && parts[0].Equals("Skins", StringComparison.OrdinalIgnoreCase) && parts[1].Trim('.').Length > 0 && !p.Suites.Contains(parts[1]))
                        p.Suites.Add(parts[1]);
                    if (parts[0].Equals("Plugins", StringComparison.OrdinalIgnoreCase) && e.Name.Length > 0) p.HasPlugins = true;
                    if (parts[0].Equals("Layouts", StringComparison.OrdinalIgnoreCase) && e.Name.Length > 0) p.HasLayouts = true;
                    if (e.FullName.Equals("RMSKIN.ini", StringComparison.OrdinalIgnoreCase))
                    {
                        using (var r = new StreamReader(e.Open()))
                        {
                            string section = "";
                            string line;
                            while ((line = r.ReadLine()) != null)
                            {
                                line = line.Trim();
                                if (line.StartsWith("[")) { section = line.Trim('[', ']'); continue; }
                                int eq = line.IndexOf('=');
                                if (eq < 0 || !section.Equals("rmskin", StringComparison.OrdinalIgnoreCase)) continue;
                                var k = line.Substring(0, eq).Trim().ToLowerInvariant();
                                var v = line.Substring(eq + 1).Trim();
                                if (k == "name") p.Name = v; else if (k == "author") p.Author = v; else if (k == "version") p.Version = v;
                            }
                        }
                    }
                }
            }
            if (p.Suites.Count == 0) throw new InvalidDataException("This package has no skins in it.");
            if (string.IsNullOrEmpty(p.Name)) p.Name = p.Suites[0];
            return p;
        }

        ZipArchive Archive()
        {
            return new ZipArchive(new MemoryStream(zip, 0, zipLength, false), ZipArchiveMode.Read);
        }

        /// Copies Skins\* into the Skins folder. Returns the .ini skins it added (relative paths).
        public List<string> Install(string root)
        {
            var added = new List<string>();
            var rootFull = Path.GetFullPath(root).TrimEnd('\\') + "\\";
            using (var a = Archive())
            {
                foreach (var e in a.Entries)
                {
                    var name = e.FullName.Replace('/', '\\');
                    if (!name.StartsWith("Skins\\", StringComparison.OrdinalIgnoreCase)) continue;
                    var rel = name.Substring(6);
                    if (rel.Length == 0) continue;
                    var target = Path.GetFullPath(Path.Combine(root, rel));
                    // Never write outside the Skins folder, whatever the package says.
                    if (!target.StartsWith(rootFull, StringComparison.OrdinalIgnoreCase)) continue;
                    if (e.Name.Length == 0) { Directory.CreateDirectory(target); continue; }
                    Directory.CreateDirectory(Path.GetDirectoryName(target));
                    using (var src = e.Open())
                    using (var dst = File.Create(target)) src.CopyTo(dst);
                    var parts = rel.Split('\\');
                    if (rel.EndsWith(".ini", StringComparison.OrdinalIgnoreCase) && parts.Length >= 2 && !parts.Any(x => x.StartsWith("@")))
                        added.Add(rel);
                }
            }
            return added;
        }
    }
}
