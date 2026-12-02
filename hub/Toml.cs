// A small TOML reader/writer: enough for Wisp's own files (wisp.toml and skin files).
// Tables, dotted/quoted table names, basic and literal strings, arrays, booleans and numbers.
using System;
using System.Collections.Generic;
using System.Globalization;
using System.Text;

namespace WispHub
{
    static class Toml
    {
        /// Table name ("" for the root) -> key -> value (string, bool, long, double or List<object>).
        public static Dictionary<string, Dictionary<string, object>> Parse(string t)
        {
            var doc = new Dictionary<string, Dictionary<string, object>>();
            var cur = new Dictionary<string, object>();
            doc[""] = cur;
            int i = 0;
            while (true)
            {
                SkipBlank(t, ref i);
                if (i >= t.Length) break;
                if (t[i] == '[')
                {
                    i++;
                    bool arrayTable = i < t.Length && t[i] == '[';
                    if (arrayTable) i++;
                    string name = ReadTableName(t, ref i);
                    if (arrayTable)
                    {
                        // [[widget]] blocks: give each its own numbered table.
                        int n = 0;
                        while (doc.ContainsKey(name + "#" + n)) n++;
                        name = name + "#" + n;
                    }
                    if (!doc.TryGetValue(name, out cur)) { cur = new Dictionary<string, object>(); doc[name] = cur; }
                    SkipLine(t, ref i);
                    continue;
                }
                string key = ReadKey(t, ref i);
                SkipSpace(t, ref i);
                if (i >= t.Length || t[i] != '=') { SkipLine(t, ref i); continue; }
                i++;
                SkipSpace(t, ref i);
                cur[key] = ReadValue(t, ref i);
                SkipLine(t, ref i);
            }
            return doc;
        }

        public static object Get(Dictionary<string, Dictionary<string, object>> doc, string table, string key)
        {
            Dictionary<string, object> t;
            object v;
            return doc.TryGetValue(table, out t) && t.TryGetValue(key, out v) ? v : null;
        }

        public static List<string> Strings(object v)
        {
            var list = new List<string>();
            var arr = v as List<object>;
            if (arr != null) foreach (var o in arr) if (o is string) list.Add((string)o);
            return list;
        }

        static void SkipSpace(string t, ref int i) { while (i < t.Length && (t[i] == ' ' || t[i] == '\t')) i++; }

        static void SkipBlank(string t, ref int i)
        {
            while (i < t.Length)
            {
                char c = t[i];
                if (c == ' ' || c == '\t' || c == '\r' || c == '\n' || c == '﻿') i++;
                else if (c == '#') { while (i < t.Length && t[i] != '\n') i++; }
                else break;
            }
        }

        static void SkipLine(string t, ref int i) { while (i < t.Length && t[i] != '\n') i++; }

        static string ReadTableName(string t, ref int i)
        {
            var sb = new StringBuilder();
            while (i < t.Length && t[i] != ']' && t[i] != '\n')
            {
                char c = t[i];
                if (c == '"' || c == '\'') { sb.Append(ReadString(t, ref i)); continue; }
                if (c != ' ' && c != '\t') sb.Append(c);
                i++;
            }
            while (i < t.Length && t[i] == ']') i++;
            return sb.ToString();
        }

        static string ReadKey(string t, ref int i)
        {
            if (t[i] == '"' || t[i] == '\'') return ReadString(t, ref i);
            int start = i;
            while (i < t.Length && (char.IsLetterOrDigit(t[i]) || t[i] == '_' || t[i] == '-' || t[i] == '.')) i++;
            if (i == start) i++;
            return t.Substring(start, i - start);
        }

        static string ReadString(string t, ref int i)
        {
            char q = t[i];
            bool multi = i + 2 < t.Length && t[i + 1] == q && t[i + 2] == q;
            i += multi ? 3 : 1;
            if (multi && i < t.Length && t[i] == '\r') i++;
            if (multi && i < t.Length && t[i] == '\n') i++;
            var sb = new StringBuilder();
            while (i < t.Length)
            {
                char c = t[i];
                if (multi ? (c == q && i + 2 < t.Length && t[i + 1] == q && t[i + 2] == q) : c == q)
                {
                    i += multi ? 3 : 1;
                    return sb.ToString();
                }
                if (!multi && c == '\n') break;
                if (q == '"' && c == '\\' && i + 1 < t.Length)
                {
                    char e = t[i + 1];
                    i += 2;
                    switch (e)
                    {
                        case 'n': sb.Append('\n'); break;
                        case 't': sb.Append('\t'); break;
                        case 'r': sb.Append('\r'); break;
                        case 'b': sb.Append('\b'); break;
                        case 'f': sb.Append('\f'); break;
                        case 'u':
                        case 'U':
                            int len = e == 'u' ? 4 : 8;
                            if (i + len <= t.Length)
                            {
                                int cp;
                                if (int.TryParse(t.Substring(i, len), NumberStyles.HexNumber, CultureInfo.InvariantCulture, out cp))
                                    sb.Append(char.ConvertFromUtf32(cp));
                                i += len;
                            }
                            break;
                        default: sb.Append(e); break;
                    }
                    continue;
                }
                sb.Append(c);
                i++;
            }
            return sb.ToString();
        }

        static object ReadValue(string t, ref int i)
        {
            if (i >= t.Length) return null;
            char c = t[i];
            if (c == '"' || c == '\'') return ReadString(t, ref i);
            if (c == '[')
            {
                i++;
                var list = new List<object>();
                while (true)
                {
                    SkipBlank(t, ref i);
                    if (i >= t.Length) break;
                    if (t[i] == ']') { i++; break; }
                    list.Add(ReadValue(t, ref i));
                    SkipBlank(t, ref i);
                    if (i < t.Length && t[i] == ',') i++;
                }
                return list;
            }
            if (c == '{')
            {
                int depth = 0;
                while (i < t.Length)
                {
                    if (t[i] == '{') depth++;
                    else if (t[i] == '}' && --depth == 0) { i++; break; }
                    i++;
                }
                return null;
            }
            int start = i;
            while (i < t.Length && t[i] != ',' && t[i] != ']' && t[i] != '\n' && t[i] != '\r' && t[i] != '#') i++;
            string raw = t.Substring(start, i - start).Trim();
            if (raw == "true") return true;
            if (raw == "false") return false;
            long l;
            if (long.TryParse(raw.Replace("_", ""), NumberStyles.Integer, CultureInfo.InvariantCulture, out l)) return l;
            double d;
            if (double.TryParse(raw.Replace("_", ""), NumberStyles.Float, CultureInfo.InvariantCulture, out d)) return d;
            return raw;
        }

        /// A TOML string literal: single-quoted when possible (no escaping of Windows paths).
        public static string Str(string s)
        {
            bool literalOk = s.IndexOf('\'') < 0;
            foreach (char c in s) if (c < ' ') literalOk = false;
            if (literalOk) return "'" + s + "'";
            var sb = new StringBuilder("\"");
            foreach (char c in s)
            {
                if (c == '"' || c == '\\') sb.Append('\\').Append(c);
                else if (c == '\n') sb.Append("\\n");
                else if (c == '\t') sb.Append("\\t");
                else if (c < ' ') sb.Append("\\u").Append(((int)c).ToString("X4"));
                else sb.Append(c);
            }
            return sb.Append('"').ToString();
        }

        public static string StrArray(List<string> items)
        {
            if (items.Count == 0) return "[]";
            var sb = new StringBuilder("[\n");
            foreach (var s in items) sb.Append("    ").Append(Str(s)).Append(",\n");
            return sb.Append("]").ToString();
        }
    }
}
