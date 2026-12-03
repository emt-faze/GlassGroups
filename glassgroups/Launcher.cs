using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
using System.Windows.Forms;

[assembly: AssemblyTitle("悬停分组 · GlassGroups")]
[assembly: AssemblyProduct("GlassGroups")]
[assembly: AssemblyDescription("液态玻璃桌面分组")]
[assembly: AssemblyVersion("0.5.1.0")]
[assembly: AssemblyFileVersion("0.5.1.0")]

internal static class Launcher {
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    private static extern IntPtr FindWindow(string cls, string title);
    [DllImport("user32.dll", SetLastError = true)]
    private static extern bool PostMessage(IntPtr hwnd, uint msg, IntPtr w, IntPtr l);

    // Follow CommandLineToArgvW quoting for paths with whitespace, quotes or a trailing slash.
    private static string Quote(string arg) {
        var s = new StringBuilder("\"");
        int slash = 0;
        foreach (char ch in arg) {
            if (ch == '\\') { slash++; continue; }
            if (ch == '"') { s.Append('\\', slash * 2 + 1); s.Append('"'); }
            else { s.Append('\\', slash); s.Append(ch); }
            slash = 0;
        }
        s.Append('\\', slash * 2);
        return s.Append('"').ToString();
    }

    [STAThread]
    private static int Main(string[] args) {
        string root = AppDomain.CurrentDomain.BaseDirectory;
        string engine = Path.Combine(root, "engine", "pecofence.exe");
        string instance = Environment.GetEnvironmentVariable("GLASSGROUPS_INSTANCE") ?? "GlassGroups";
        if (Array.IndexOf(args, "--quit") >= 0) {
            string title = "GlassGroups." + instance;
            var hwnd = FindWindow("PecoFence.Control", title);
            if (hwnd == IntPtr.Zero) return 0;
            if (!PostMessage(hwnd, 0x10, IntPtr.Zero, IntPtr.Zero)) return 2;
            for (int i = 0; i < 100 && FindWindow("PecoFence.Control", title) != IntPtr.Zero; i++) Thread.Sleep(100);
            return FindWindow("PecoFence.Control", title) == IntPtr.Zero ? 0 : 3;
        }
        bool wait = Array.IndexOf(args, "--wait") >= 0;
        var arguments = new List<string>();
        foreach (var arg in args) if (arg != "--wait") arguments.Add(Quote(arg));
        try {
            var start = new ProcessStartInfo(engine, String.Join(" ", arguments.ToArray()));
            start.WorkingDirectory = Path.GetDirectoryName(engine);
            start.UseShellExecute = false;
            start.EnvironmentVariables["PECODESK_GROUP_VIEW"] = "1";
            start.EnvironmentVariables["PECOFENCE_INSTANCE"] = instance;
            if (Array.IndexOf(args, "--portable") >= 0 && String.IsNullOrEmpty(start.EnvironmentVariables["GLASSGROUPS_PROFILE"]))
                start.EnvironmentVariables["GLASSGROUPS_PROFILE"] = Path.Combine(root, "Data");
            using (var child = Process.Start(start)) {
                if (!wait) return 0;
                child.WaitForExit();
                return child.ExitCode;
            }
        } catch (Exception e) {
            MessageBox.Show("无法启动桌面分组。\n请确认安装目录中的 engine 文件夹完整。\n\n" + e.Message,
                "悬停分组 · GlassGroups", MessageBoxButtons.OK, MessageBoxIcon.Error);
            return 1;
        }
    }
}
