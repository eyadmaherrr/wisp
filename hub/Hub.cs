// Wisp Hub: the control centre for Wisp. Lists Wisp and Rainmeter skins with on/off switches,
// shows what Wisp is doing and what it costs, and holds the settings.
// Only runs while open; Wisp itself keeps running without it.
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Threading;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using System.Windows.Input;
using Ellipse = System.Windows.Shapes.Ellipse;
using System.Windows.Interop;
using System.Windows.Markup;
using System.Windows.Media;
using System.Windows.Media.Animation;
using System.Windows.Media.Imaging;
using System.Windows.Threading;
using WinForms = System.Windows.Forms;

[assembly: AssemblyTitle("Wisp Hub")]
[assembly: AssemblyProduct("Wisp")]
[assembly: AssemblyDescription("Control centre for Wisp desktop widgets")]
[assembly: AssemblyCopyright("Eyad Maher")]
[assembly: AssemblyVersion(WispHub.Wisp.Version)]
[assembly: AssemblyFileVersion(WispHub.Wisp.Version)]

namespace WispHub
{
    static class Program
    {
        [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindow(string cls, string title);
        [DllImport("user32.dll")] static extern bool ShowWindow(IntPtr h, int cmd);
        [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr h);

        [STAThread]
        static void Main(string[] args)
        {
            // A wisp:// link from the website's widget builder or library ("Add to Wisp").
            var link = args.FirstOrDefault(a => a.StartsWith("wisp:", StringComparison.OrdinalIgnoreCase));
            if (link != null)
            {
                new Application { ShutdownMode = ShutdownMode.OnExplicitShutdown };
                LinkImport.Run(link);
                return;
            }
            // WispHub.exe --page Widgets|Rainmeter|Settings opens on that page.
            string start = "Home";
            for (int i = 0; i + 1 < args.Length; i++) if (args[i] == "--page") start = args[i + 1];
            bool first;
            using (var m = new Mutex(true, "Local\\Wisp.Hub", out first))
            {
                if (!first)
                {
                    var h = FindWindow(null, "Wisp Hub");
                    if (h != IntPtr.Zero) { ShowWindow(h, 9); SetForegroundWindow(h); }
                    return;
                }
                var app = new Application { ShutdownMode = ShutdownMode.OnMainWindowClose };
                app.Resources.MergedDictionaries.Add(Theme.Styles());
                app.Run(new HubWindow(start));
            }
        }
    }

    static class Theme
    {
        public static readonly Color Bg = C("#0E0F14"), Side = C("#12141B"), Card = C("#181A23"), CardHover = C("#1E2130"),
            Line = C("#262938"), Text = C("#F2F3F7"), Muted = C("#9A9DAD"), Dim = C("#6B6F80"),
            Blue = C("#66BFFF"), Violet = C("#A68CFF"), Green = C("#3DD68C"), Amber = C("#FFB547"), Red = C("#FF5F57");
        public static readonly FontFamily Font = new FontFamily("Segoe UI Variable Text, Segoe UI");
        public static readonly FontFamily Display = new FontFamily("Segoe UI Variable Display, Segoe UI");
        public static readonly FontFamily Icons = new FontFamily("Segoe Fluent Icons, Segoe MDL2 Assets");

        public static Color C(string hex) { return (Color)ColorConverter.ConvertFromString(hex); }
        public static SolidColorBrush B(Color c) { var b = new SolidColorBrush(c); return b; }
        public static Brush Accent
        {
            get { return new LinearGradientBrush(Blue, Violet, new Point(0, 0), new Point(1, 1)); }
        }

        /// Slim dark scrollbars (the default ones are light grey).
        public static ResourceDictionary Styles()
        {
            const string xaml = @"
<ResourceDictionary xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation'
                    xmlns:x='http://schemas.microsoft.com/winfx/2006/xaml'>
  <Style TargetType='ScrollBar'>
    <Setter Property='Width' Value='10'/>
    <Setter Property='Background' Value='Transparent'/>
    <Setter Property='Template'>
      <Setter.Value>
        <ControlTemplate TargetType='ScrollBar'>
          <Track x:Name='PART_Track' IsDirectionReversed='True'>
            <Track.Thumb>
              <Thumb>
                <Thumb.Template>
                  <ControlTemplate TargetType='Thumb'>
                    <Border CornerRadius='3' Background='#33FFFFFF' Margin='3,2'/>
                  </ControlTemplate>
                </Thumb.Template>
              </Thumb>
            </Track.Thumb>
          </Track>
        </ControlTemplate>
      </Setter.Value>
    </Setter>
  </Style>
  <Style TargetType='ToolTip'>
    <Setter Property='Background' Value='#1E2130'/>
    <Setter Property='Foreground' Value='#F2F3F7'/>
    <Setter Property='BorderBrush' Value='#262938'/>
    <Setter Property='Padding' Value='8,5'/>
  </Style>
</ResourceDictionary>";
            return (ResourceDictionary)XamlReader.Parse(xaml);
        }

        public static TextBlock T(string text, double size, Color color, bool bold = false)
        {
            return new TextBlock
            {
                Text = text, FontSize = size, Foreground = B(color), FontFamily = size >= 20 ? Display : Font,
                FontWeight = bold ? FontWeights.SemiBold : FontWeights.Normal, TextWrapping = TextWrapping.Wrap,
            };
        }

        public static TextBlock Icon(string glyph, double size, Color color)
        {
            return new TextBlock { Text = glyph, FontFamily = Icons, FontSize = size, Foreground = B(color), VerticalAlignment = VerticalAlignment.Center };
        }

        public static Border CardBox(UIElement child, Thickness? pad = null)
        {
            return new Border
            {
                Background = B(Card), CornerRadius = new CornerRadius(12), Padding = pad ?? new Thickness(18, 16, 18, 16),
                BorderBrush = B(Line), BorderThickness = new Thickness(1), Margin = new Thickness(0, 0, 0, 10), Child = child,
            };
        }

        public static void Fade(UIElement e, double to, int ms)
        {
            e.BeginAnimation(UIElement.OpacityProperty, new DoubleAnimation(to, TimeSpan.FromMilliseconds(ms)) { EasingFunction = new CubicEase { EasingMode = EasingMode.EaseOut } });
        }
    }

    /// A rounded button: plain (dark surface) or primary (blue-violet gradient).
    class Btn : Border
    {
        public event Action Click;
        readonly bool primary;
        bool down;

        public Btn(string text, string glyph = null, bool primary = false)
        {
            this.primary = primary;
            CornerRadius = new CornerRadius(8);
            Padding = new Thickness(14, 7, 14, 7);
            Margin = new Thickness(0, 0, 8, 0);
            Cursor = Cursors.Hand;
            Background = primary ? Theme.Accent : Theme.B(Theme.C("#232634"));
            var row = new StackPanel { Orientation = Orientation.Horizontal };
            var fg = primary ? Theme.C("#0B0C10") : Theme.Text;
            if (glyph != null)
            {
                var ic = Theme.Icon(glyph, 12, fg);
                ic.Margin = new Thickness(0, 1, 7, 0);
                row.Children.Add(ic);
            }
            var t = Theme.T(text, 13, fg, primary);
            t.TextWrapping = TextWrapping.NoWrap;
            row.Children.Add(t);
            Child = row;
            MouseEnter += delegate { Opacity = 0.88; };
            MouseLeave += delegate { Opacity = 1; down = false; };
            MouseLeftButtonDown += delegate (object s, MouseButtonEventArgs e) { down = true; e.Handled = true; };
            MouseLeftButtonUp += delegate (object s, MouseButtonEventArgs e)
            {
                if (down && Click != null) Click();
                down = false;
                e.Handled = true;
            };
        }

        public bool Enabled
        {
            set { IsHitTestVisible = value; Opacity = value ? 1 : 0.4; }
        }
    }

    /// An iOS-style switch.
    class Toggle : Border
    {
        public event Action<bool> Changed;
        readonly Border knob;
        readonly TranslateTransform move = new TranslateTransform();
        bool on;

        public Toggle(bool initial)
        {
            Width = 42; Height = 24; CornerRadius = new CornerRadius(12);
            Cursor = Cursors.Hand;
            VerticalAlignment = VerticalAlignment.Center;
            knob = new Border
            {
                Width = 18, Height = 18, CornerRadius = new CornerRadius(9), Background = Brushes.White,
                HorizontalAlignment = HorizontalAlignment.Left, Margin = new Thickness(3, 0, 0, 0), RenderTransform = move,
            };
            Child = knob;
            Set(initial, false);
            MouseLeftButtonUp += delegate (object s, MouseButtonEventArgs e)
            {
                Set(!on, true);
                if (Changed != null) Changed(on);
                e.Handled = true;
            };
        }

        public bool On { get { return on; } }

        public void Set(bool value, bool animate)
        {
            on = value;
            var target = on ? 18.0 : 0.0;
            Background = on ? Theme.Accent : Theme.B(Theme.C("#343849"));
            if (animate) move.BeginAnimation(TranslateTransform.XProperty, new DoubleAnimation(target, TimeSpan.FromMilliseconds(160)) { EasingFunction = new CubicEase { EasingMode = EasingMode.EaseOut } });
            else { move.BeginAnimation(TranslateTransform.XProperty, null); move.X = target; }
        }
    }

    class HubWindow : Window
    {
        [DllImport("dwmapi.dll")] static extern int DwmSetWindowAttribute(IntPtr h, int attr, ref int value, int size);

        readonly StackPanel nav = new StackPanel();
        readonly ContentControl host = new ContentControl();
        readonly Dictionary<string, Border> navItems = new Dictionary<string, Border>();
        readonly Ellipse statusDot = new Ellipse { Width = 8, Height = 8 };
        readonly TextBlock statusText = Theme.T("", 12, Theme.Muted);
        readonly DispatcherTimer timer = new DispatcherTimer { Interval = TimeSpan.FromSeconds(1) };
        readonly Usage usage = new Usage();
        string page = "Home";
        WispStatus status;
        DateTime lastConfigWrite, lastSkinsWrite;
        Action liveUpdate;

        public HubWindow(string startPage)
        {
            Title = "Wisp Hub";
            Width = 960; Height = 660; MinWidth = 780; MinHeight = 520;
            WindowStartupLocation = WindowStartupLocation.CenterScreen;
            Background = Theme.B(Theme.Bg);
            FontFamily = Theme.Font;
            UseLayoutRounding = true;
            SnapsToDevicePixels = true;
            try
            {
                using (var ic = System.Drawing.Icon.ExtractAssociatedIcon(Assembly.GetExecutingAssembly().Location))
                    Icon = Imaging.CreateBitmapSourceFromHIcon(ic.Handle, Int32Rect.Empty, BitmapSizeOptions.FromEmptyOptions());
            }
            catch { }

            var root = new Grid();
            root.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(220) });
            root.ColumnDefinitions.Add(new ColumnDefinition());

            // Sidebar
            var side = new DockPanel { Background = Theme.B(Theme.Side), LastChildFill = false };
            var brand = new StackPanel { Orientation = Orientation.Horizontal, Margin = new Thickness(22, 22, 0, 26) };
            var orb = new Ellipse { Width = 26, Height = 26, Fill = Theme.Accent, Margin = new Thickness(0, 0, 10, 0) };
            brand.Children.Add(orb);
            var name = Theme.T("Wisp", 20, Theme.Text, true);
            brand.Children.Add(name);
            var hubLabel = Theme.T("Hub", 20, Theme.Dim);
            hubLabel.Margin = new Thickness(6, 0, 0, 0);
            brand.Children.Add(hubLabel);
            DockPanel.SetDock(brand, Dock.Top);
            side.Children.Add(brand);

            nav.Margin = new Thickness(12, 0, 12, 0);
            AddNav("Home", "");
            AddNav("Widgets", "");
            AddNav("Rainmeter", "");
            AddNav("Settings", "");
            DockPanel.SetDock(nav, Dock.Top);
            side.Children.Add(nav);

            var foot = new StackPanel { Orientation = Orientation.Horizontal, Margin = new Thickness(24, 0, 0, 22) };
            statusDot.Margin = new Thickness(0, 1, 8, 0);
            statusDot.VerticalAlignment = VerticalAlignment.Center;
            foot.Children.Add(statusDot);
            foot.Children.Add(statusText);
            DockPanel.SetDock(foot, Dock.Bottom);
            side.Children.Add(foot);
            root.Children.Add(side);

            var scroll = new ScrollViewer { VerticalScrollBarVisibility = ScrollBarVisibility.Auto, Content = host, Focusable = false };
            host.Margin = new Thickness(34, 26, 30, 26);
            Grid.SetColumn(scroll, 1);
            root.Children.Add(scroll);
            Content = root;

            SourceInitialized += delegate
            {
                // Dark title bar to match.
                int on = 1;
                DwmSetWindowAttribute(new WindowInteropHelper(this).Handle, 20, ref on, 4);
            };
            timer.Tick += delegate { Tick(); };
            Activated += delegate { if (FilesChanged()) Show(page); timer.Start(); Tick(); };
            Deactivated += delegate { /* keep ticking slowly while visible; stop when minimized */ };
            StateChanged += delegate { if (WindowState == WindowState.Minimized) timer.Stop(); else timer.Start(); };
            Closed += delegate { timer.Stop(); };

            status = Wisp.Status();
            Show(startPage);
            UpdateStatus();
        }

        // ---------------------------------------------------------------- frame

        void AddNav(string label, string glyph)
        {
            var row = new StackPanel { Orientation = Orientation.Horizontal };
            var ic = Theme.Icon(glyph, 15, Theme.Muted);
            ic.Margin = new Thickness(0, 0, 12, 0);
            row.Children.Add(ic);
            row.Children.Add(Theme.T(label, 14, Theme.Muted));
            var item = new Border { CornerRadius = new CornerRadius(8), Padding = new Thickness(12, 9, 12, 9), Margin = new Thickness(0, 0, 0, 2), Child = row, Cursor = Cursors.Hand, Background = Brushes.Transparent };
            item.MouseEnter += delegate { if (page != label) item.Background = Theme.B(Theme.C("#1A1D28")); };
            item.MouseLeave += delegate { if (page != label) item.Background = Brushes.Transparent; };
            item.MouseLeftButtonUp += delegate { Show(label); };
            navItems[label] = item;
            nav.Children.Add(item);
        }

        void Show(string which)
        {
            page = which;
            foreach (var kv in navItems)
            {
                bool sel = kv.Key == which;
                kv.Value.Background = sel ? Theme.B(Theme.C("#20233A")) : Brushes.Transparent;
                var row = (StackPanel)kv.Value.Child;
                ((TextBlock)row.Children[0]).Foreground = Theme.B(sel ? Theme.Blue : Theme.Muted);
                ((TextBlock)row.Children[1]).Foreground = Theme.B(sel ? Theme.Text : Theme.Muted);
            }
            liveUpdate = null;
            lastConfigWrite = Stamp(Wisp.ConfigPath);
            lastSkinsWrite = DirStamp(Wisp.SkinsDir);
            FrameworkElement content;
            switch (which)
            {
                case "Widgets": content = WidgetsPage(); break;
                case "Rainmeter": content = RainmeterPage(); break;
                case "Settings": content = SettingsPage(); break;
                default: content = HomePage(); break;
            }
            content.Opacity = 0;
            host.Content = content;
            Theme.Fade(content, 1, 180);
        }

        static DateTime Stamp(string f) { return File.Exists(f) ? File.GetLastWriteTimeUtc(f) : DateTime.MinValue; }
        static DateTime DirStamp(string d)
        {
            if (!Directory.Exists(d)) return DateTime.MinValue;
            var t = Directory.GetLastWriteTimeUtc(d);
            foreach (var f in Directory.GetFiles(d, "*.toml")) { var x = File.GetLastWriteTimeUtc(f); if (x > t) t = x; }
            return t;
        }

        /// Wisp's tray menu or an editor may have changed things while the Hub was in the background.
        bool FilesChanged()
        {
            return Stamp(Wisp.ConfigPath) != lastConfigWrite || DirStamp(Wisp.SkinsDir) != lastSkinsWrite;
        }

        void Tick()
        {
            var was = status;
            status = Wisp.Status();
            usage.Sample();
            UpdateStatus();
            if (was.Running != status.Running || was.Hidden != status.Hidden) { if (page == "Home") Show("Home"); }
            else if (liveUpdate != null) liveUpdate();
        }

        void UpdateStatus()
        {
            statusDot.Fill = Theme.B(!status.Running ? Theme.Red : status.Hidden ? Theme.Amber : Theme.Green);
            statusText.Text = !status.Running ? "Wisp is not running" : status.Hidden ? "Widgets hidden" : status.Paused ? "Running · paused" : "Running";
        }

        /// Tell Wisp to reload, starting it first if it isn't running.
        void Apply()
        {
            if (Wisp.Status().Running) Wisp.Send(Wisp.CmdReload);
        }

        static StackPanel Header(string title, string subtitle)
        {
            var p = new StackPanel { Margin = new Thickness(0, 0, 0, 18) };
            p.Children.Add(Theme.T(title, 28, Theme.Text, true));
            if (subtitle != null)
            {
                var s = Theme.T(subtitle, 13, Theme.Muted);
                s.Margin = new Thickness(0, 4, 0, 0);
                p.Children.Add(s);
            }
            return p;
        }

        static StackPanel Buttons(params UIElement[] items)
        {
            var row = new StackPanel { Orientation = Orientation.Horizontal, Margin = new Thickness(0, 0, 0, 16) };
            foreach (var i in items) row.Children.Add(i);
            return row;
        }

        static TextBlock Section(string text)
        {
            var t = Theme.T(text.ToUpperInvariant(), 11, Theme.Dim, true);
            t.Margin = new Thickness(2, 14, 0, 8);
            return t;
        }

        /// A card row: title + subtitle on the left, controls on the right.
        static Border Row(string title, string subtitle, params UIElement[] right)
        {
            var g = new Grid();
            g.ColumnDefinitions.Add(new ColumnDefinition());
            g.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
            var left = new StackPanel { VerticalAlignment = VerticalAlignment.Center, Margin = new Thickness(0, 0, 16, 0) };
            left.Children.Add(Theme.T(title, 14, Theme.Text, true));
            if (!string.IsNullOrEmpty(subtitle))
            {
                var s = Theme.T(subtitle, 12, Theme.Muted);
                s.Margin = new Thickness(0, 3, 0, 0);
                s.TextTrimming = TextTrimming.CharacterEllipsis;
                s.MaxHeight = 36;
                left.Children.Add(s);
            }
            g.Children.Add(left);
            var r = new StackPanel { Orientation = Orientation.Horizontal, VerticalAlignment = VerticalAlignment.Center };
            foreach (var e in right) r.Children.Add(e);
            Grid.SetColumn(r, 1);
            g.Children.Add(r);
            return Theme.CardBox(g, new Thickness(18, 13, 16, 13));
        }

        static Border Small(string text, Action click, string tip = null)
        {
            var t = Theme.T(text, 12, Theme.Muted);
            t.TextWrapping = TextWrapping.NoWrap;
            var b = new Border { Child = t, Padding = new Thickness(10, 5, 10, 5), CornerRadius = new CornerRadius(6), Cursor = Cursors.Hand, Margin = new Thickness(0, 0, 10, 0), Background = Brushes.Transparent, VerticalAlignment = VerticalAlignment.Center };
            if (tip != null) b.ToolTip = tip;
            b.MouseEnter += delegate { b.Background = Theme.B(Theme.C("#262A3A")); t.Foreground = Theme.B(Theme.Text); };
            b.MouseLeave += delegate { b.Background = Brushes.Transparent; t.Foreground = Theme.B(Theme.Muted); };
            b.MouseLeftButtonUp += delegate (object s, MouseButtonEventArgs e) { click(); e.Handled = true; };
            return b;
        }

        // ----------------------------------------------------------------- home

        FrameworkElement HomePage()
        {
            var p = new StackPanel();
            p.Children.Add(Header("Home", null));

            // Status card
            var card = new StackPanel();
            var top = new StackPanel { Orientation = Orientation.Horizontal };
            var dot = new Ellipse { Width = 12, Height = 12, Margin = new Thickness(0, 2, 12, 0), VerticalAlignment = VerticalAlignment.Center };
            var headline = Theme.T("", 20, Theme.Text, true);
            top.Children.Add(dot);
            top.Children.Add(headline);
            card.Children.Add(top);
            var detail = Theme.T("", 13, Theme.Muted);
            detail.Margin = new Thickness(24, 4, 0, 18);
            card.Children.Add(detail);

            var stats = new UniformGrid { Columns = 3, Margin = new Thickness(0, 0, 0, 18) };
            Func<string, TextBlock[]> tile = label =>
            {
                var b = new StackPanel { Margin = new Thickness(0, 0, 10, 0) };
                var v = Theme.T("–", 24, Theme.Text, true);
                var l = Theme.T(label, 12, Theme.Muted);
                b.Children.Add(v);
                b.Children.Add(l);
                stats.Children.Add(new Border { Background = Theme.B(Theme.C("#12141C")), CornerRadius = new CornerRadius(10), Padding = new Thickness(16, 12, 16, 12), Margin = new Thickness(0, 0, 10, 0), Child = b });
                return new[] { v, l };
            };
            var cpu = tile("CPU (of the whole PC)");
            var mem = tile("Memory");
            var count = tile("Widgets on screen");
            card.Children.Add(stats);

            var actions = new StackPanel { Orientation = Orientation.Horizontal };
            card.Children.Add(actions);
            p.Children.Add(Theme.CardBox(card, new Thickness(22, 20, 22, 20)));

            Action refresh = () =>
            {
                dot.Fill = Theme.B(!status.Running ? Theme.Red : status.Hidden ? Theme.Amber : Theme.Green);
                headline.Text = !status.Running ? "Wisp isn't running" : status.Hidden ? "Widgets are hidden" : "Wisp is running";
                detail.Text = !status.Running
                    ? (Wisp.ExePath == null ? "wisp.exe wasn't found. Reinstall Wisp with WispSetup.exe." : "Start it to bring your widgets back.")
                    : status.Paused ? "Paused: a fullscreen window covers your widgets, or the screen is locked. Nothing is being drawn."
                    : status.Hidden ? "Wisp does no work while widgets are hidden."
                    : "Only what changes is redrawn, so it stays close to zero.";
                bool live = status.Running && usage.MemoryMb > 0;
                cpu[0].Text = live ? (usage.CpuPercent < 0.01 ? "0.00%" : usage.CpuPercent.ToString("0.00") + "%") : "–";
                mem[0].Text = live ? usage.MemoryMb.ToString("0") + " MB" : "–";
                count[0].Text = status.Running ? status.Widgets.ToString() : "–";
            };
            liveUpdate = refresh;
            refresh();

            if (status.Running)
            {
                var hide = new Btn(status.Hidden ? "Show widgets" : "Hide widgets", status.Hidden ? "" : "", true);
                hide.Click += delegate { Wisp.Send(Wisp.CmdToggle); Thread.Sleep(120); Tick(); Show("Home"); };
                var reload = new Btn("Reload skins", "");
                reload.Click += delegate { Wisp.Send(Wisp.CmdReload); };
                var quit = new Btn("Quit Wisp", "");
                quit.Click += delegate
                {
                    Wisp.Send(Wisp.CmdQuit);
                    for (int i = 0; i < 20 && Wisp.Status().Running; i++) Thread.Sleep(100);
                    Tick();
                    Show("Home");
                };
                actions.Children.Add(hide);
                actions.Children.Add(reload);
                actions.Children.Add(quit);
            }
            else
            {
                var start = new Btn("Start Wisp", "", true);
                start.Enabled = Wisp.ExePath != null;
                start.Click += delegate
                {
                    Wisp.Start();
                    for (int i = 0; i < 30 && !Wisp.Status().Running; i++) Thread.Sleep(100);
                    Tick();
                    Show("Home");
                };
                actions.Children.Add(start);
            }

            // Problems
            p.Children.Add(Section("Skin problems"));
            var problems = Wisp.Problems();
            if (problems.Count == 0)
            {
                p.Children.Add(Row("No problems", "Every enabled skin loaded completely."));
            }
            else
            {
                var list = new StackPanel();
                foreach (var line in problems.Take(12))
                {
                    var t = Theme.T("• " + line, 12.5, Theme.Muted);
                    t.Margin = new Thickness(0, 0, 0, 5);
                    list.Children.Add(t);
                }
                if (problems.Count > 12) list.Children.Add(Theme.T("…and " + (problems.Count - 12) + " more", 12, Theme.Dim));
                var open = new Btn("Open log", "");
                open.Margin = new Thickness(0, 10, 0, 0);
                open.HorizontalAlignment = HorizontalAlignment.Left;
                open.Click += delegate { Wisp.Open(Wisp.LogPath); };
                list.Children.Add(open);
                var hint = Theme.T("Usually a Rainmeter plugin or option Wisp doesn't support yet. The rest of the skin still works.", 12, Theme.Dim);
                hint.Margin = new Thickness(0, 10, 0, 0);
                list.Children.Add(hint);
                p.Children.Add(Theme.CardBox(list));
            }
            return p;
        }

        // -------------------------------------------------------------- widgets

        FrameworkElement WidgetsPage()
        {
            var p = new StackPanel();
            p.Children.Add(Header("Wisp widgets", "Skins in " + Wisp.SkinsDir + ". Saving a file updates the widget instantly."));
            var add = new Btn("New widget", "", true);
            add.Click += NewWidget;
            var folder = new Btn("Open folder", "");
            folder.Click += delegate { Directory.CreateDirectory(Wisp.SkinsDir); Wisp.Open(Wisp.SkinsDir); };
            var builder = new Btn("Widget builder", "");
            builder.ToolTip = "Design a widget in your browser and add it with one click";
            builder.Click += delegate { Wisp.Web("/builder"); };
            var library = new Btn("Widget library", "");
            library.Click += delegate { Wisp.Web("/library"); };
            var guide = new Btn("Skin guide", "");
            guide.Click += delegate { Wisp.Web("/docs/skins"); };
            p.Children.Add(Buttons(add, builder, library, folder, guide));

            var cfg = Config.Load();
            var skins = Skins.ListWisp();
            if (skins.Count == 0) p.Children.Add(Row("No widgets yet", "Click New widget to make one."));
            foreach (var s in skins)
            {
                var skin = s;
                var file = Path.GetFileName(skin.File);
                bool on = !cfg.Disabled.Any(d => d.Equals(file, StringComparison.OrdinalIgnoreCase));
                var sw = new Toggle(on);
                sw.Changed += v =>
                {
                    var c = Config.Load();
                    c.Disabled.RemoveAll(d => d.Equals(file, StringComparison.OrdinalIgnoreCase));
                    if (!v) c.Disabled.Add(file);
                    c.Save();
                    lastConfigWrite = Stamp(Wisp.ConfigPath);
                    Apply();
                };
                var sub = file + (skin.Width > 0 ? "  ·  " + skin.Width + " × " + skin.Height : "") + (skin.Valid ? "" : "  ·  can't be read; open it to fix");
                p.Children.Add(Row(skin.Name, sub,
                    Small("Edit", () => Wisp.Edit(skin.File), "Open in Notepad. Saving updates the widget."),
                    Small("Reset position", () => Wisp.ResetPosition(skin.Name), "Put it back where the skin file says"),
                    sw));
            }
            return p;
        }

        void NewWidget()
        {
            Directory.CreateDirectory(Wisp.SkinsDir);
            int n = 1;
            while (File.Exists(Path.Combine(Wisp.SkinsDir, "widget-" + n + ".toml"))) n++;
            var path = Path.Combine(Wisp.SkinsDir, "widget-" + n + ".toml");
            File.WriteAllText(path,
                "# A new Wisp widget. Save this file to see changes. Guide: " + Wisp.Site + "/docs/skins\n\n" +
                "[skin]\nname = \"My widget " + n + "\"\nx = 200\ny = 200\nwidth = 220\nheight = 96\nradius = 14\nbackground = \"#121420D1\"\n\n" +
                "[[widget]]\ntype = \"text\"\nx = 16\ny = 10\ntext = \"{time}\"\nsize = 26\nweight = \"semibold\"\n\n" +
                "[[widget]]\ntype = \"text\"\nx = 16\ny = 50\ntext = \"CPU {cpu}%   RAM {ram}%\"\nsize = 12\ncolor = \"#FFFFFFA0\"\n\n" +
                "[[widget]]\ntype = \"bar\"\nx = 16\ny = 74\nw = 188\nh = 5\nvalue = \"cpu\"\ncolor = \"#66BFFF\"\n",
                new System.Text.UTF8Encoding(false));
            Wisp.Edit(path);
            Show("Widgets");
        }

        // ------------------------------------------------------------ rainmeter

        FrameworkElement RainmeterPage()
        {
            var p = new StackPanel();
            var cfg = Config.Load();
            var root = Skins.RainmeterRoot(cfg);
            p.Children.Add(Header("Rainmeter skins", root == null
                ? "No Rainmeter Skins folder found. Choose one, or import a .rmskin package to create it."
                : "From " + root + ". Rainmeter doesn't need to be running."));

            var import = new Btn("Import .rmskin…", "", true);
            import.Click += delegate { ImportRmskin(root); };
            var change = new Btn("Change folder…", "");
            change.Click += delegate
            {
                using (var d = new WinForms.FolderBrowserDialog { Description = "Choose your Rainmeter Skins folder", SelectedPath = root ?? Skins.DefaultRainmeterRoot })
                {
                    if (d.ShowDialog() != WinForms.DialogResult.OK) return;
                    var c = Config.Load();
                    c.RmPath = d.SelectedPath;
                    c.Save();
                    Apply();
                    Show("Rainmeter");
                }
            };
            var open = new Btn("Open folder", "");
            open.Enabled = root != null;
            open.Click += delegate { Wisp.Open(root); };
            var guide = new Btn("What's supported", "");
            guide.Click += delegate { Wisp.Web("/docs/rainmeter"); };
            p.Children.Add(Buttons(import, change, open, guide));

            var all = Skins.ListRainmeter(root);
            if (root != null && all.Count == 0) p.Children.Add(Row("No skins in this folder", "Import a .rmskin package or copy a skin folder here."));

            foreach (var suite in all.GroupBy(s => s.Suite))
            {
                var author = suite.Select(s => s.Author).FirstOrDefault(a => !string.IsNullOrEmpty(a));
                p.Children.Add(Section(suite.Key + (author != null ? "  ·  by " + author : "")));
                foreach (var config in suite.GroupBy(s => s.Config))
                {
                    var variants = config.ToList();
                    var enabled = variants.FirstOrDefault(v => cfg.RmSkins.Any(x => x.Equals(v.Rel, StringComparison.OrdinalIgnoreCase)));
                    var chosen = enabled ?? variants[0];
                    var title = config.Key.Substring(suite.Key.Length).TrimStart('\\');
                    if (title.Length == 0) title = suite.Key;
                    title = title.Replace("\\", " › ");
                    var info = chosen.Information;
                    if (info != null) info = info.Replace("|", " ").Replace("#CRLF#", " ");

                    var sw = new Toggle(enabled != null);
                    var controls = new List<UIElement>();
                    // Variant picker: small pills, like Rainmeter's "Variants" menu.
                    if (variants.Count > 1)
                    {
                        var pills = new StackPanel { Orientation = Orientation.Horizontal, Margin = new Thickness(0, 0, 10, 0) };
                        var current = chosen;
                        foreach (var v in variants)
                        {
                            var variant = v;
                            bool sel = variant == current;
                            var t = Theme.T(variant.Variant, 12, sel ? Theme.Text : Theme.Muted, sel);
                            t.TextWrapping = TextWrapping.NoWrap;
                            var pill = new Border
                            {
                                Child = t, Padding = new Thickness(10, 4, 10, 4), CornerRadius = new CornerRadius(6), Cursor = Cursors.Hand,
                                Background = Theme.B(sel ? Theme.C("#2A2F48") : Theme.C("#1F2230")), Margin = new Thickness(0, 0, 4, 0),
                            };
                            pill.MouseLeftButtonUp += delegate
                            {
                                var c = Config.Load();
                                bool wasOn = c.RmSkins.Any(x => variants.Any(vv => vv.Rel.Equals(x, StringComparison.OrdinalIgnoreCase)));
                                c.RmSkins.RemoveAll(x => variants.Any(vv => vv.Rel.Equals(x, StringComparison.OrdinalIgnoreCase)));
                                // Picking a variant turns the skin on with it.
                                c.RmSkins.Add(variant.Rel);
                                c.Save();
                                Apply();
                                Show("Rainmeter");
                            };
                            pills.Children.Add(pill);
                        }
                        controls.Add(pills);
                    }
                    if (enabled != null)
                        controls.Add(Small("Reset position", () => Wisp.ResetPosition(config.Key), "Back to where Rainmeter had it"));
                    controls.Add(sw);
                    sw.Changed += on =>
                    {
                        var c = Config.Load();
                        c.RmSkins.RemoveAll(x => variants.Any(vv => vv.Rel.Equals(x, StringComparison.OrdinalIgnoreCase)));
                        if (on) c.RmSkins.Add(chosen.Rel);
                        c.Save();
                        lastConfigWrite = Stamp(Wisp.ConfigPath);
                        Apply();
                    };
                    p.Children.Add(Row(title, info, controls.ToArray()));
                }
            }
            return p;
        }

        void ImportRmskin(string root)
        {
            var dlg = new Microsoft.Win32.OpenFileDialog { Filter = "Rainmeter skin packages (*.rmskin)|*.rmskin|All files|*.*", Title = "Import a Rainmeter skin" };
            if (dlg.ShowDialog(this) != true) return;
            try
            {
                var pkg = RmskinPackage.Open(dlg.FileName);
                var target = root ?? Skins.DefaultRainmeterRoot;
                var existing = pkg.Suites.Where(s => Directory.Exists(Path.Combine(target, s))).ToList();
                var msg = "Install \"" + pkg.Name + "\"" + (pkg.Author != null ? " by " + pkg.Author : "") + (pkg.Version != null ? " (" + pkg.Version + ")" : "") +
                          " into\n" + target + "?\n\nSkins: " + string.Join(", ", pkg.Suites);
                if (existing.Count > 0) msg += "\n\nThis replaces files in: " + string.Join(", ", existing);
                if (pkg.HasPlugins) msg += "\n\nIt includes Rainmeter plugins (DLLs). Wisp doesn't run plugins, so parts that need them will be empty.";
                if (MessageBox.Show(this, msg, "Import Rainmeter skin", MessageBoxButton.OKCancel, MessageBoxImage.Question) != MessageBoxResult.OK) return;
                Directory.CreateDirectory(target);
                var added = pkg.Install(target);
                // Turn on the first skin of each suite so something appears right away.
                var c = Config.Load();
                if (root == null) c.RmPath = null;
                foreach (var g in added.GroupBy(a => a.Split('\\')[0]))
                {
                    var first = g.OrderBy(a => a.Count(ch => ch == '\\')).ThenBy(a => a, StringComparer.OrdinalIgnoreCase).First();
                    var folder = Path.GetDirectoryName(first);
                    c.RmSkins.RemoveAll(x => Path.GetDirectoryName(x).Equals(folder, StringComparison.OrdinalIgnoreCase));
                    c.RmSkins.Add(first);
                }
                c.Save();
                Apply();
                Show("Rainmeter");
            }
            catch (Exception ex)
            {
                MessageBox.Show(this, "Couldn't import this file:\n" + ex.Message, "Import Rainmeter skin", MessageBoxButton.OK, MessageBoxImage.Warning);
            }
        }

        // -------------------------------------------------------------- weather

        /// Where weather widgets get their forecast. Search uses Open-Meteo (free, no account).
        Border WeatherCard(Config cfg)
        {
            var box = new StackPanel();
            var current = Theme.T(cfg.WeatherLat.HasValue
                ? "Weather is for " + (string.IsNullOrEmpty(cfg.WeatherPlace) ? cfg.WeatherLat.Value.ToString("0.00") + ", " + cfg.WeatherLon.Value.ToString("0.00") : cfg.WeatherPlace) + "."
                : "No location yet. Weather widgets show \"Set your location in Wisp Hub\" until you pick one.", 13, Theme.Text, true);
            box.Children.Add(current);
            var hint = Theme.T("Forecasts come from Open-Meteo, refreshed every 15 minutes. Only the location below is sent.", 12, Theme.Muted);
            hint.Margin = new Thickness(0, 3, 0, 12);
            box.Children.Add(hint);

            var row = new StackPanel { Orientation = Orientation.Horizontal };
            var input = new TextBox
            {
                Width = 260, Padding = new Thickness(8, 6, 8, 6), FontSize = 13, Background = Theme.B(Theme.C("#0D0F16")), Foreground = Theme.B(Theme.Text),
                BorderBrush = Theme.B(Theme.Line), CaretBrush = Theme.B(Theme.Text), VerticalContentAlignment = VerticalAlignment.Center,
                Text = cfg.WeatherPlace ?? "",
            };
            row.Children.Add(input);
            var search = new Btn("Search", "\uE721", true);
            search.Margin = new Thickness(8, 0, 0, 0);
            row.Children.Add(search);
            var units = new Toggle(cfg.Fahrenheit);
            var unitsLabel = Theme.T("°F", 13, Theme.Muted);
            unitsLabel.Margin = new Thickness(18, 0, 8, 0);
            unitsLabel.VerticalAlignment = VerticalAlignment.Center;
            row.Children.Add(unitsLabel);
            row.Children.Add(units);
            box.Children.Add(row);

            var results = new StackPanel { Margin = new Thickness(0, 10, 0, 0) };
            box.Children.Add(results);

            units.Changed += on =>
            {
                var c = Config.Load();
                c.Fahrenheit = on;
                if (c.WeatherLat.HasValue) { c.Save(); Apply(); }
                else c.Save();
            };
            Action run = async () =>
            {
                if (input.Text.Trim().Length < 2) return;
                results.Children.Clear();
                results.Children.Add(Theme.T("Searching…", 12.5, Theme.Muted));
                List<Place> found;
                try { found = await WeatherSearch.Find(input.Text); }
                catch (Exception ex)
                {
                    results.Children.Clear();
                    results.Children.Add(Theme.T("Couldn't search: " + ex.Message, 12.5, Theme.Amber));
                    return;
                }
                results.Children.Clear();
                if (found.Count == 0) { results.Children.Add(Theme.T("No places found. Try the city's name in English.", 12.5, Theme.Muted)); return; }
                foreach (var pl in found)
                {
                    var place = pl;
                    results.Children.Add(Small("📍  " + place, () =>
                    {
                        var c = Config.Load();
                        c.WeatherLat = place.Lat;
                        c.WeatherLon = place.Lon;
                        c.WeatherPlace = place.Name;
                        c.Save();
                        lastConfigWrite = Stamp(Wisp.ConfigPath);
                        Apply();
                        Show("Settings");
                    }, place.Lat.ToString("0.00") + ", " + place.Lon.ToString("0.00")));
                }
            };
            search.Click += () => run();
            input.KeyDown += (o, e) => { if (e.Key == Key.Enter) run(); };
            return Theme.CardBox(box);
        }

        // ------------------------------------------------------------- settings

        FrameworkElement SettingsPage()
        {
            var p = new StackPanel();
            p.Children.Add(Header("Settings", null));
            var cfg = Config.Load();

            p.Children.Add(Section("General"));
            var auto = new Toggle(Wisp.Autostart);
            auto.Changed += v => { Wisp.Autostart = v; auto.Set(Wisp.Autostart, false); };
            p.Children.Add(Row("Start with Windows", Wisp.ExePath != null ? "Starts " + Wisp.ExePath + " when you sign in." : "wisp.exe wasn't found next to Wisp Hub.", auto));

            var pause = new Toggle(cfg.PauseFullscreen);
            pause.Changed += v => { var c = Config.Load(); c.PauseFullscreen = v; c.Save(); Apply(); };
            p.Children.Add(Row("Pause behind fullscreen apps",
                "Widgets covered by a fullscreen game, video or app stop updating until you can see them. Always-on-top widgets hide during games.", pause));

            p.Children.Add(Section("Weather"));
            p.Children.Add(WeatherCard(cfg));

            p.Children.Add(Section("Folders"));
            p.Children.Add(Row("Your Wisp data", Wisp.DataDir + "  ·  skins, settings, positions", Small("Open", () => { Directory.CreateDirectory(Wisp.DataDir); Wisp.Open(Wisp.DataDir); })));
            p.Children.Add(Row("Program", Wisp.AppDir, Small("Open", () => Wisp.Open(Wisp.AppDir))));

            p.Children.Add(Section("About"));
            var about = new StackPanel();
            about.Children.Add(Theme.T("Wisp " + Wisp.Version, 15, Theme.Text, true));
            var blurb = Theme.T("Lightweight desktop widgets for Windows. Runs its own skins and Rainmeter skins, redraws only what changes, and pauses when nobody can see it.", 12.5, Theme.Muted);
            blurb.Margin = new Thickness(0, 4, 0, 12);
            about.Children.Add(blurb);
            var docs = new StackPanel { Orientation = Orientation.Horizontal };
            var g1 = new Btn("Skin guide", ""); g1.Click += delegate { Wisp.Web("/docs/skins"); };
            var g2 = new Btn("Rainmeter compatibility", ""); g2.Click += delegate { Wisp.Web("/docs/rainmeter"); };
            var g3 = new Btn("Widget builder", ""); g3.Click += delegate { Wisp.Web("/builder"); };
            docs.Children.Add(g1);
            docs.Children.Add(g2);
            docs.Children.Add(g3);
            about.Children.Add(docs);
            p.Children.Add(Theme.CardBox(about));
            return p;
        }
    }
}
