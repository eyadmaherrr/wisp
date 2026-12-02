// Wisp Setup: installs Wisp for the current user (no admin needed): wisp.exe, Wisp Hub and the guides,
// Start menu shortcuts, optional start-with-Windows and desktop shortcut, and an entry in
// Settings > Apps with a real uninstaller. The program files are embedded by build.ps1.
//
//   WispSetup.exe              show the installer window
//   WispSetup.exe /S           install silently (start with Windows on, no desktop shortcut)
//   WispSetup.exe /uninstall   remove Wisp (add /S to skip the questions; your skins are kept)
using System;
using System.Diagnostics;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Threading;
using System.Windows.Forms;
using Microsoft.Win32;

[assembly: AssemblyTitle("Wisp Setup")]
[assembly: AssemblyProduct("Wisp")]
[assembly: AssemblyDescription("Installs Wisp, lightweight desktop widgets for Windows")]
[assembly: AssemblyCopyright("Eyad Maher")]
[assembly: AssemblyVersion(WispSetup.Setup.Version)]
[assembly: AssemblyFileVersion(WispSetup.Setup.Version)]

namespace WispSetup
{
    static class Setup
    {
        public const string AppName = "Wisp", Version = "0.2.0", Publisher = "Eyad Maher";
        const string UninstallKey = @"Software\Microsoft\Windows\CurrentVersion\Uninstall\Wisp";
        const string RunKey = @"Software\Microsoft\Windows\CurrentVersion\Run";
        // wisp:// links ("Add to Wisp" on the website) open Wisp Hub.
        const string ProtocolKey = @"Software\Classes\wisp";
        // Embedded resource name -> file in the install folder.
        static readonly string[][] Payload =
        {
            new[] { "wisp.exe", "wisp.exe" },
            new[] { "WispHub.exe", "WispHub.exe" },
        };

        public static readonly string InstallDir = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "Programs", "Wisp");
        public static readonly string DataDir = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.UserProfile), "Wisp");
        static string AppExe { get { return Path.Combine(InstallDir, "wisp.exe"); } }
        static string HubExe { get { return Path.Combine(InstallDir, "WispHub.exe"); } }
        static string Uninstaller { get { return Path.Combine(InstallDir, "Uninstall Wisp.exe"); } }
        static string StartMenuDir { get { return Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Programs), "Wisp"); } }
        static string DesktopLink { get { return Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory), "Wisp Hub.lnk"); } }

        public static bool IsInstalled { get { return File.Exists(AppExe); } }

        [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindow(string cls, string title);
        [DllImport("user32.dll")] static extern bool PostMessage(IntPtr h, uint msg, IntPtr w, IntPtr l);

        [STAThread]
        static int Main(string[] args)
        {
            bool uninstall = args.Any(a => a.Equals("/uninstall", StringComparison.OrdinalIgnoreCase));
            bool silent = args.Any(a => a.Equals("/S", StringComparison.OrdinalIgnoreCase) || a.Equals("/silent", StringComparison.OrdinalIgnoreCase));
            Application.EnableVisualStyles();
            try
            {
                if (uninstall)
                {
                    bool deleteData = false;
                    if (!silent)
                    {
                        if (MessageBox.Show("Remove Wisp from this PC?", "Uninstall Wisp", MessageBoxButtons.YesNo, MessageBoxIcon.Question) != DialogResult.Yes) return 1;
                        deleteData = Directory.Exists(DataDir) && MessageBox.Show(
                            "Also delete your Wisp skins, settings and widget positions?\n\n" + DataDir +
                            "\n\nChoose No to keep them in case you install Wisp again. Your Rainmeter skins are never touched.",
                            "Uninstall Wisp", MessageBoxButtons.YesNo, MessageBoxIcon.Question, MessageBoxDefaultButton.Button2) == DialogResult.Yes;
                    }
                    Uninstall(deleteData);
                    if (!silent) MessageBox.Show("Wisp has been removed.", "Uninstall Wisp", MessageBoxButtons.OK, MessageBoxIcon.Information);
                    return 0;
                }
                if (silent)
                {
                    Install(true, false, true, false);
                    return 0;
                }
                Application.Run(new SetupForm());
                return 0;
            }
            catch (Exception e)
            {
                if (!silent) MessageBox.Show(e.Message, "Wisp Setup", MessageBoxButtons.OK, MessageBoxIcon.Error);
                return 2;
            }
        }

        /// Ask Wisp to quit (it removes its tray icon cleanly), then make sure it and the Hub are gone.
        static void StopWisp()
        {
            var core = FindWindow("WispCore", "Wisp");
            if (core != IntPtr.Zero) PostMessage(core, 0x0111, new IntPtr(3), IntPtr.Zero);
            for (int i = 0; i < 30 && Process.GetProcessesByName("wisp").Length > 0; i++) Thread.Sleep(100);
            foreach (var p in Process.GetProcessesByName("wisp").Concat(Process.GetProcessesByName("WispHub")))
            {
                try { p.Kill(); p.WaitForExit(3000); } catch { }
            }
        }

        public static void Install(bool startWithWindows, bool desktopShortcut, bool launch, bool openHub)
        {
            StopWisp();
            Directory.CreateDirectory(InstallDir);
            // The guides moved to the website; remove the copies older versions installed.
            var oldDocs = Path.Combine(InstallDir, "docs");
            if (Directory.Exists(oldDocs)) Directory.Delete(oldDocs, true);
            var asm = Assembly.GetExecutingAssembly();
            foreach (var item in Payload)
            {
                using (var resource = asm.GetManifestResourceStream(item[0]))
                {
                    if (resource == null) throw new InvalidOperationException("This installer is missing " + item[0] + ". Rebuild it with build.ps1.");
                    using (var file = File.Create(Path.Combine(InstallDir, item[1]))) resource.CopyTo(file);
                }
            }
            var self = asm.Location;
            if (!string.Equals(self, Uninstaller, StringComparison.OrdinalIgnoreCase)) File.Copy(self, Uninstaller, true);

            Directory.CreateDirectory(StartMenuDir);
            CreateShortcut(Path.Combine(StartMenuDir, "Wisp Hub.lnk"), HubExe, null, "Manage your Wisp widgets");
            CreateShortcut(Path.Combine(StartMenuDir, "Wisp.lnk"), AppExe, HubExe, "Start Wisp desktop widgets");
            if (desktopShortcut) CreateShortcut(DesktopLink, HubExe, null, "Manage your Wisp widgets");
            else if (File.Exists(DesktopLink)) File.Delete(DesktopLink);

            using (var run = Registry.CurrentUser.CreateSubKey(RunKey))
            {
                if (startWithWindows) run.SetValue(AppName, "\"" + AppExe + "\"");
                else run.DeleteValue(AppName, false);
            }

            using (var proto = Registry.CurrentUser.CreateSubKey(ProtocolKey))
            {
                proto.SetValue("", "URL:Wisp widget");
                proto.SetValue("URL Protocol", "");
                using (var icon = proto.CreateSubKey("DefaultIcon")) icon.SetValue("", "\"" + HubExe + "\",0");
                using (var cmd = proto.CreateSubKey(@"shell\open\command")) cmd.SetValue("", "\"" + HubExe + "\" \"%1\"");
            }

            long size = Payload.Sum(p => new FileInfo(Path.Combine(InstallDir, p[1])).Length) + new FileInfo(Uninstaller).Length;
            using (var key = Registry.CurrentUser.CreateSubKey(UninstallKey))
            {
                key.SetValue("DisplayName", AppName);
                key.SetValue("DisplayVersion", Version);
                key.SetValue("Publisher", Publisher);
                key.SetValue("DisplayIcon", HubExe);
                key.SetValue("InstallLocation", InstallDir);
                key.SetValue("UninstallString", "\"" + Uninstaller + "\" /uninstall");
                key.SetValue("QuietUninstallString", "\"" + Uninstaller + "\" /uninstall /S");
                key.SetValue("NoModify", 1, RegistryValueKind.DWord);
                key.SetValue("NoRepair", 1, RegistryValueKind.DWord);
                key.SetValue("EstimatedSize", (int)(size / 1024), RegistryValueKind.DWord);
                key.SetValue("InstallDate", DateTime.Now.ToString("yyyyMMdd"));
            }

            if (launch) Process.Start(new ProcessStartInfo(AppExe) { WorkingDirectory = InstallDir });
            if (openHub) Process.Start(new ProcessStartInfo(HubExe) { WorkingDirectory = InstallDir });
        }

        public static void Uninstall(bool deleteData)
        {
            StopWisp();
            using (var run = Registry.CurrentUser.OpenSubKey(RunKey, true))
            {
                // Only remove the sign-in entry if it starts this copy (a dev build may own it).
                var v = run == null ? null : run.GetValue(AppName) as string;
                if (v != null && v.Trim('"').Equals(AppExe, StringComparison.OrdinalIgnoreCase)) run.DeleteValue(AppName, false);
            }
            if (Directory.Exists(StartMenuDir)) Directory.Delete(StartMenuDir, true);
            if (File.Exists(DesktopLink)) File.Delete(DesktopLink);
            Registry.CurrentUser.DeleteSubKeyTree(UninstallKey, false);
            Registry.CurrentUser.DeleteSubKeyTree(ProtocolKey, false);
            foreach (var p in Payload)
            {
                var f = Path.Combine(InstallDir, p[1]);
                if (File.Exists(f)) File.Delete(f);
            }
            if (deleteData && Directory.Exists(DataDir)) Directory.Delete(DataDir, true);

            // This uninstaller may be running from the install folder, so remove the folder after it exits.
            Process.Start(new ProcessStartInfo("cmd.exe", "/c timeout /t 2 /nobreak >nul & rmdir /s /q \"" + InstallDir + "\"")
            {
                CreateNoWindow = true,
                UseShellExecute = false,
                WindowStyle = ProcessWindowStyle.Hidden
            });
        }

        static void CreateShortcut(string path, string target, string icon, string description)
        {
            var type = Type.GetTypeFromProgID("WScript.Shell");
            object shell = Activator.CreateInstance(type);
            object link = null;
            try
            {
                link = type.InvokeMember("CreateShortcut", BindingFlags.InvokeMethod, null, shell, new object[] { path });
                var lt = link.GetType();
                lt.InvokeMember("TargetPath", BindingFlags.SetProperty, null, link, new object[] { target });
                lt.InvokeMember("WorkingDirectory", BindingFlags.SetProperty, null, link, new object[] { Path.GetDirectoryName(target) });
                lt.InvokeMember("Description", BindingFlags.SetProperty, null, link, new object[] { description });
                lt.InvokeMember("IconLocation", BindingFlags.SetProperty, null, link, new object[] { (icon ?? target) + ",0" });
                lt.InvokeMember("Save", BindingFlags.InvokeMethod, null, link, null);
            }
            finally
            {
                if (link != null) Marshal.FinalReleaseComObject(link);
                Marshal.FinalReleaseComObject(shell);
            }
        }
    }

    /// The installer window: dark, one screen, a few choices.
    class SetupForm : Form
    {
        static readonly Color Background = Color.FromArgb(14, 15, 20), Muted = Color.FromArgb(154, 157, 173),
            Blue = Color.FromArgb(102, 191, 255), Violet = Color.FromArgb(166, 140, 255), Green = Color.FromArgb(61, 214, 140);
        readonly CheckBox startup, desktop, launch;
        readonly Button action;
        readonly Label status;
        bool done;

        public SetupForm()
        {
            Text = "Wisp Setup";
            AutoScaleMode = AutoScaleMode.Dpi;
            ClientSize = new Size(480, 372);
            FormBorderStyle = FormBorderStyle.FixedDialog;
            MaximizeBox = false;
            MinimizeBox = false;
            StartPosition = FormStartPosition.CenterScreen;
            BackColor = Background;
            ForeColor = Color.White;
            Font = new Font("Segoe UI", 9.75f);
            try { Icon = Icon.ExtractAssociatedIcon(Application.ExecutablePath); } catch { }

            var orb = new Panel { Location = new Point(30, 30), Size = new Size(34, 34) };
            orb.Paint += (s, e) =>
            {
                e.Graphics.SmoothingMode = SmoothingMode.AntiAlias;
                using (var b = new LinearGradientBrush(new Rectangle(0, 0, 34, 34), Blue, Violet, 45f))
                    e.Graphics.FillEllipse(b, 1, 1, 31, 31);
            };
            Controls.Add(orb);
            Controls.Add(new Label { Text = "Wisp", Font = new Font("Segoe UI Semibold", 22f), AutoSize = true, Location = new Point(72, 22) });
            Controls.Add(new Label { Text = "v" + Setup.Version, ForeColor = Muted, AutoSize = true, Location = new Point(150, 36) });
            Controls.Add(new Label
            {
                Text = "Lightweight desktop widgets for Windows. Runs its own skins and your Rainmeter skins, " +
                       "and uses almost no CPU. Wisp Hub lets you turn widgets on and off and change settings.",
                ForeColor = Muted,
                Location = new Point(30, 80),
                Size = new Size(420, 58)
            });
            Controls.Add(new Label
            {
                Text = "Installs for you only (no admin needed) into:\n" + Setup.InstallDir,
                ForeColor = Muted,
                Font = new Font("Segoe UI", 8.5f),
                Location = new Point(30, 146),
                Size = new Size(420, 36)
            });

            startup = Check("Start Wisp when I sign in to Windows", 196, true);
            desktop = Check("Add a Wisp Hub shortcut to the desktop", 224, false);
            launch = Check("Start Wisp and open Wisp Hub when setup finishes", 252, true);

            status = new Label { ForeColor = Muted, Location = new Point(30, 312), Size = new Size(290, 40), TextAlign = ContentAlignment.MiddleLeft };
            Controls.Add(status);

            action = new Button
            {
                Text = Setup.IsInstalled ? "Update" : "Install",
                Size = new Size(124, 36),
                Location = new Point(326, 314),
                FlatStyle = FlatStyle.Flat,
                BackColor = Blue,
                ForeColor = Color.FromArgb(11, 12, 16),
                Font = new Font("Segoe UI Semibold", 10f),
                Cursor = Cursors.Hand
            };
            action.FlatAppearance.BorderSize = 0;
            action.Click += OnAction;
            Controls.Add(action);
            AcceptButton = action;
            if (Setup.IsInstalled) status.Text = "Wisp is already installed; this updates it. Your skins and settings stay.";
        }

        CheckBox Check(string text, int top, bool on)
        {
            var box = new CheckBox { Text = text, Checked = on, AutoSize = true, Location = new Point(30, top), FlatStyle = FlatStyle.Standard, ForeColor = Color.White, BackColor = Background };
            Controls.Add(box);
            return box;
        }

        void OnAction(object sender, EventArgs e)
        {
            if (done) { Close(); return; }
            action.Enabled = false;
            status.ForeColor = Muted;
            status.Text = "Installing…";
            Refresh();
            try
            {
                Setup.Install(startup.Checked, desktop.Checked, launch.Checked, launch.Checked);
                done = true;
                status.ForeColor = Green;
                status.Text = launch.Checked ? "Installed. Your widgets are on the desktop." : "Installed. Find Wisp Hub in the Start menu.";
                action.Text = "Close";
            }
            catch (Exception ex)
            {
                status.ForeColor = Color.FromArgb(255, 95, 87);
                status.Text = "Couldn't install: " + ex.Message;
            }
            action.Enabled = true;
        }
    }
}
