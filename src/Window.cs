using System.Runtime.InteropServices;
using System.Text.Json;
using Microsoft.Web.WebView2.Core;
using Microsoft.Web.WebView2.WinForms;

namespace Bunbun;

/// <summary>Вікно зі сторінкою web/. Команди сторінки виконує Tray.</summary>
public sealed class MainWindow : Form
{
    const string Home = "https://bunbun.example/";
    readonly WebView2 view = new() { Dock = DockStyle.Fill };
    readonly Tray tray;

    public MainWindow(Tray tray)
    {
        this.tray = tray;
        Text = "Bunbun";
        Icon = Icon.ExtractAssociatedIcon(Environment.ProcessPath!);
        StartPosition = FormStartPosition.CenterScreen;
        Controls.Add(view);
        Load += async (_, _) => { Fit(); await Start(); };
        Resize += (_, _) => { if (view.CoreWebView2 is { } w) w.MemoryUsageTargetLevel = WindowState == FormWindowState.Minimized ? CoreWebView2MemoryUsageTargetLevel.Low : CoreWebView2MemoryUsageTargetLevel.Normal; };
    }

    /// <summary>Масштаб екрана точно відомий лише тоді, коли вікно вже створене.</summary>
    void Fit()
    {
        var area = Screen.FromControl(this).WorkingArea;
        Size In(int w, int h) => new(Math.Min(w * DeviceDpi / 96, area.Width), Math.Min(h * DeviceDpi / 96, area.Height));
        MinimumSize = In(1060, 700);
        var size = In(1320, 860);
        Bounds = new(area.X + (area.Width - size.Width) / 2, area.Y + (area.Height - size.Height) / 2, size.Width, size.Height);
    }

    public void Tint(bool night)
    {
        var c = night ? Color.FromArgb(0x18, 0x20, 0x35) : Color.FromArgb(0xb4, 0xd6, 0xdf);
        BackColor = view.DefaultBackgroundColor = c;
        var dark = night ? 1 : 0;
        DwmSetWindowAttribute(Handle, 20, ref dark, 4);
        var caption = c.R | c.G << 8 | c.B << 16;
        DwmSetWindowAttribute(Handle, 35, ref caption, 4);
    }

    async Task Start()
    {
        try
        {
            var data = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "Bunbun", "webview");
            await view.EnsureCoreWebView2Async(await CoreWebView2Environment.CreateAsync(null, data));
        }
        catch (WebView2RuntimeNotFoundException)
        {
            MessageBox.Show("Потрібен Microsoft Edge WebView2 Runtime.", "Bunbun");
            return;
        }
        // Вікно могли закрити, поки браузер запускався.
        if (IsDisposed) return;
        var web = view.CoreWebView2;
        web.SetVirtualHostNameToFolderMapping("bunbun.example", Path.Combine(AppContext.BaseDirectory, "web"), CoreWebView2HostResourceAccessKind.DenyCors);
        (web.Settings.AreDefaultContextMenusEnabled, web.Settings.IsStatusBarEnabled, web.Settings.IsZoomControlEnabled) = (false, false, false);
        web.Settings.AreBrowserAcceleratorKeysEnabled = false;
        // Лише власна сторінка: жодних переходів і вікон назовні.
        web.NavigationStarting += (_, e) => e.Cancel = !e.Uri.StartsWith(Home);
        web.NewWindowRequested += (_, e) => e.Handled = true;
        web.WebMessageReceived += async (_, e) => await Receive(e.WebMessageAsJson);
        web.Navigate(Home + "index.html");
        if (Program.Option("--shot") is { } dir) await Shoot(web, dir);
    }

    public async Task<bool> HasDrafts()
    {
        try { return view.CoreWebView2 is { } w && await w.ExecuteScriptAsync("window.hasDrafts?.() ?? false") == "true"; }
        catch (Exception e) when (e is InvalidOperationException or COMException) { return false; }
    }

    /// <summary>Для розробки: --shot тека --steps файл. Рядок «назва|js» виконує js і зберігає назва.png; без назви лише виконує.</summary>
    async Task Shoot(CoreWebView2 web, string dir)
    {
        await Task.Delay(4500);
        foreach (var line in File.ReadLines(Program.Option("--steps")!).Where(l => l.Contains('|')))
        {
            var (name, js) = (line[..line.IndexOf('|')], line[(line.IndexOf('|') + 1)..]);
            Console.WriteLine($"{name}: {await web.ExecuteScriptAsync(js)}");
            await Task.Delay(1400);
            if (name == "") continue;
            using var f = File.Create(Path.Combine(dir, name + ".png"));
            await web.CapturePreviewAsync(CoreWebView2CapturePreviewImageFormat.Png, f);
        }
        tray.Quit();
    }

    public void Send(object o)
    {
        if (!IsDisposed && view.CoreWebView2 is { } w) w.PostWebMessageAsJson(JsonSerializer.Serialize(o, Program.Json));
    }

    async Task Receive(string json)
    {
        using var doc = JsonDocument.Parse(json);
        var id = doc.RootElement.GetProperty("id").GetInt32();
        try
        {
            var a = doc.RootElement.TryGetProperty("args", out var x) ? x : default;
            Send(new { id, ok = await tray.Handle(doc.RootElement.GetProperty("cmd").GetString()!, a) });
        }
        catch (Exception e) when (e is DeviceException or JsonException or IOException or UnauthorizedAccessException or InvalidOperationException or FormatException)
        {
            Send(new { id, error = e.Message, asleep = e is AsleepException });
        }
    }

    [DllImport("dwmapi.dll")] static extern int DwmSetWindowAttribute(nint h, int a, ref int v, int n);
}