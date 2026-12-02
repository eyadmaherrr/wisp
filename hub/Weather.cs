// Weather location for Wisp: search a city (Open-Meteo geocoding, free, no account) and save it to wisp.toml.
using System;
using System.Collections;
using System.Collections.Generic;
using System.Globalization;
using System.Net;
using System.Text;
using System.Threading.Tasks;
using System.Web.Script.Serialization;

namespace WispHub
{
    class Place
    {
        public string Name, Detail;
        public double Lat, Lon;
        public override string ToString() { return Name + (string.IsNullOrEmpty(Detail) ? "" : ", " + Detail); }
    }

    static class WeatherSearch
    {
        public static Task<List<Place>> Find(string query)
        {
            return Task.Run(() =>
            {
                ServicePointManager.SecurityProtocol |= SecurityProtocolType.Tls12;
                var url = "https://geocoding-api.open-meteo.com/v1/search?count=6&language=en&format=json&name=" + Uri.EscapeDataString(query.Trim());
                string json;
                using (var web = new WebClient { Encoding = Encoding.UTF8 })
                {
                    web.Headers[HttpRequestHeader.UserAgent] = "WispHub/" + Wisp.Version;
                    json = web.DownloadString(url);
                }
                var list = new List<Place>();
                var root = new JavaScriptSerializer().Deserialize<Dictionary<string, object>>(json);
                object results;
                if (root == null || !root.TryGetValue("results", out results) || !(results is ArrayList)) return list;
                foreach (var o in (ArrayList)results)
                {
                    var d = o as Dictionary<string, object>;
                    if (d == null) continue;
                    Func<string, string> s = k => { object v; return d.TryGetValue(k, out v) && v != null ? Convert.ToString(v, CultureInfo.InvariantCulture) : null; };
                    var parts = new List<string>();
                    if (!string.IsNullOrEmpty(s("admin1")) && s("admin1") != s("name")) parts.Add(s("admin1"));
                    if (!string.IsNullOrEmpty(s("country"))) parts.Add(s("country"));
                    list.Add(new Place
                    {
                        Name = s("name"), Detail = string.Join(", ", parts),
                        Lat = Convert.ToDouble(d["latitude"], CultureInfo.InvariantCulture),
                        Lon = Convert.ToDouble(d["longitude"], CultureInfo.InvariantCulture),
                    });
                }
                return list;
            });
        }
    }
}
