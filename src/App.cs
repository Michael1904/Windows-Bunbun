using System.Diagnostics;
using System.IO;
using System.Runtime.InteropServices;
using System.Text.Json;
using System.Windows;
using System.Windows.Interop;
using System.Windows.Threading;
using Microsoft.Web.WebView2.Core;
using Microsoft.Web.WebView2.Wpf;
using Microsoft.Win32;
using Forms = System.Windows.Forms;

namespace PeriphCtl;

public sealed record Rule(string Exe, int Dpi);

public sealed record Config
{
    public string Theme { get; init; } = "day";
    public string MouseLook { get; init; } = "black";
    public string HeadLook { get; init; } = "black";
    public bool Notify { get; init; } = true;
    public int LowBattery { get; init; } = 20;
    public Rule[] Rules { get; init; } = [];
    /// <summary>Навушники не віддають еквалайзер назад, тому пам'ятаємо надіслане.</summary>
    public EqBand[]? Eq { get; init; }

    const string FileName = "config.json";

    public static Config Load()
    {
        try { return Store.ReadText(FileName) is { } s ? JsonSerializer.Deserialize<Config>(s, Program.Json) ?? new() : new(); }
        catch (JsonException) { return new(); }
    }

    public void Save() => Store.WriteText(FileName, JsonSerializer.Serialize(this, Program.Json));
}

/// <summary>Обмін із пристроями: з кожним по черзі й не в потоці вікна.</summary>
public sealed class Hub
{
    readonly SemaphoreSlim mouse = new(1), head = new(1), kb = new(1);

    static async Task<T> Locked<T>(SemaphoreSlim s, Func<T> f)
    {
        await s.WaitAsync();
        try { return await Task.Run(f); }
        finally { s.Release(); }
    }

    public Task<T> Mouse<T>(Func<Mouse, T> f) => Locked(mouse, () => { using var m = PeriphCtl.Mouse.Connect(); return f(m); });
    public Task<T> Head<T>(Func<Headset, T> f) => Locked(head, () => { using var h = Headset.Connect(); return f(h); });
    public Task<T> Kb<T>(Func<Keyboard, T> f, int patience = 0) => Locked(kb, () => { using var k = Keyboard.Connect(patience); return f(k); });
}

public sealed class MainWindow : Window
{
    const string RunKey = @"Software\Microsoft\Windows\CurrentVersion\Run";
    readonly Hub hub = new();
    readonly WebView2 view = new();
    readonly Forms.NotifyIcon tray = new();
    readonly DispatcherTimer battery = new() { Interval = TimeSpan.FromSeconds(60) }, focus = new() { Interval = TimeSpan.FromSeconds(1) };
    readonly Dictionary<string, (int Percent, bool Charging)> charge = [];
    readonly HashSet<string> warned = [];
    Config cfg = Config.Load();
    bool quitting, checking, told;
    /// <summary>DPI, який був до правила; null — правило не діє.</summary>
    int? dpiBefore;
    Rule? active;
    long kbNext;

    public MainWindow()
    {
        Title = "periphctl";
        (Width, Height, MinWidth, MinHeight) = (1320, 860, 1060, 700);
        WindowStartupLocation = WindowStartupLocation.CenterScreen;
        Content = view;
        Paint();
        SourceInitialized += (_, _) => Paint();
        Loaded += async (_, _) => await Start();
        Closing += (_, e) =>
        {
            // Хрестик ховає в трей: звідти працюють нагадування й правила.
            if (quitting) return;
            e.Cancel = true;
            Hide();
            if (!told) tray.ShowBalloonTip(5000, "periphctl лишається в треї", "Щоб закрити зовсім, вибери «Вийти» в меню іконки.", Forms.ToolTipIcon.None);
            told = true;
        };
        tray.Icon = System.Drawing.Icon.ExtractAssociatedIcon(Environment.ProcessPath!);
        tray.Text = "periphctl";
        tray.Visible = true;
        tray.MouseClick += (_, e) => { if (e.Button == Forms.MouseButtons.Left) Reveal(); };
        var menu = new Forms.ContextMenuStrip();
        menu.Items.Add("Відкрити", null, (_, _) => Reveal());
        menu.Items.Add("Вийти", null, (_, _) => Quit());
        tray.ContextMenuStrip = menu;
        battery.Tick += async (_, _) => await CheckBattery();
        battery.Start();
        focus.Tick += async (_, _) => await FollowFocus();
        focus.Start();
        _ = CheckBattery();
    }

    public void Reveal()
    {
        Show();
        if (WindowState == WindowState.Minimized) WindowState = WindowState.Normal;
        Activate();
    }

    void Quit()
    {
        quitting = true;
        tray.Visible = false;
        tray.Dispose();
        System.Windows.Application.Current.Shutdown();
    }

    bool Night => cfg.Theme == "night";

    void Paint()
    {
        var c = Night ? System.Windows.Media.Color.FromRgb(0x18, 0x20, 0x35) : System.Windows.Media.Color.FromRgb(0xb4, 0xd6, 0xdf);
        Background = new System.Windows.Media.SolidColorBrush(c);
        view.DefaultBackgroundColor = System.Drawing.Color.FromArgb(c.R, c.G, c.B);
        var h = new WindowInteropHelper(this).Handle;
        if (h == 0) return;
        var dark = Night ? 1 : 0;
        DwmSetWindowAttribute(h, 20, ref dark, 4);
        var caption = c.R | c.G << 8 | c.B << 16;
        DwmSetWindowAttribute(h, 35, ref caption, 4);
    }

    async Task Start()
    {
        try
        {
            var data = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "periphctl", "webview");
            await view.EnsureCoreWebView2Async(await CoreWebView2Environment.CreateAsync(null, data));
        }
        catch (WebView2RuntimeNotFoundException)
        {
            System.Windows.MessageBox.Show("Потрібен Microsoft Edge WebView2 Runtime.", "periphctl");
            return;
        }
        var web = view.CoreWebView2;
        web.SetVirtualHostNameToFolderMapping("periphctl.example", Path.Combine(AppContext.BaseDirectory, "web"), CoreWebView2HostResourceAccessKind.DenyCors);
        (web.Settings.AreDefaultContextMenusEnabled, web.Settings.IsStatusBarEnabled, web.Settings.IsZoomControlEnabled) = (false, false, false);
        web.Settings.AreBrowserAcceleratorKeysEnabled = false;
        // Лише власна сторінка: жодних переходів і вікон назовні.
        web.NavigationStarting += (_, e) => e.Cancel = !e.Uri.StartsWith("https://periphctl.example/");
        web.NewWindowRequested += (_, e) => e.Handled = true;
        web.WebMessageReceived += async (_, e) => await Receive(e.WebMessageAsJson);
        var shot = Program.Option("--shot");
        web.Navigate("https://periphctl.example/index.html" + (Program.Option("--page") is { } p ? "#" + p : ""));
        if (shot != null) await Shoot(web, shot);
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
        Quit();
    }

    void Send(object o)
    {
        if (view.CoreWebView2 != null) view.CoreWebView2.PostWebMessageAsJson(JsonSerializer.Serialize(o, Program.Json));
    }

    async Task Receive(string json)
    {
        using var doc = JsonDocument.Parse(json);
        var id = doc.RootElement.GetProperty("id").GetInt32();
        try
        {
            var a = doc.RootElement.TryGetProperty("args", out var x) ? x : default;
            Send(new { id, ok = await Handle(doc.RootElement.GetProperty("cmd").GetString()!, a) });
        }
        catch (Exception e) when (e is DeviceException or JsonException or IOException or UnauthorizedAccessException or InvalidOperationException or FormatException)
        {
            Send(new { id, error = e.Message, asleep = e is AsleepException });
        }
    }

    static T Arg<T>(JsonElement a) => a.Deserialize<T>(Program.Json) ?? throw new DeviceException("Порожній запит");

    /// <summary>Стільки зміна чекає, поки людина розбудить клавіатуру.</summary>
    const int Patient = 20_000;

    async Task<object?> Handle(string cmd, JsonElement a)
    {
        static object? Do(Action f) { f(); return null; }
        switch (cmd)
        {
            case "app.info": return new { config = cfg, ghub = Process.GetProcessesByName("lghub_agent").Length > 0, autostart = Autostart, backup = Store.ReadBackup("f75-backup.bin") != null, mouseBackup = Store.ReadBackup("g305-sectors.bin") != null };
            case "app.config":
                cfg = Arg<Config>(a);
                cfg.Save();
                Paint();
                warned.Clear();
                return null;
            case "app.autostart": Autostart = a.GetBoolean(); return Autostart;
            case "mouse.state": return Note("mouse", await hub.Mouse(m => m.State()));
            case "mouse.memory": return await hub.Mouse(m => m.Memory());
            case "mouse.setMemory": { var m = Arg<MouseMemory>(a); return await hub.Mouse(x => x.SetMemory(m)); }
            case "mouse.restore": return await hub.Mouse(m => m.Restore());
            case "mouse.factory": return await hub.Mouse(m => m.Factory());
            case "mouse.dpi": { var d = a.GetInt32(); return await hub.Mouse(m => { m.SetDpi(d); return m.State(); }); }
            case "mouse.level": { var l = a.GetInt32(); return await hub.Mouse(m => { m.SetLevel(l); return m.State(); }); }
            case "head.state": return Note("head", await hub.Head(h => h.State()));
            case "head.sidetone": { var v = a.GetInt32(); return await hub.Head(h => { h.SetSidetone(v); return h.State(); }); }
            case "head.sleep": { var v = a.GetInt32(); return await hub.Head(h => { h.SetSleep(v); return h.State(); }); }
            case "head.noise": { var v = a.GetBoolean(); return await hub.Head(h => { h.SetNoise(v); return h.State(); }); }
            case "head.limiter": { var v = a.GetBoolean(); return await hub.Head(h => { h.SetLimiter(v); return h.State(); }); }
            case "head.eq":
            {
                var eq = Arg<EqBand[]>(a);
                await hub.Head(h => Do(() => h.SetEq(eq)));
                cfg = cfg with { Eq = eq };
                cfg.Save();
                return null;
            }
            case "kb.state": return Note("kb", await hub.Kb(k => k.State()));
            case "kb.light": return await hub.Kb(k => k.Light());
            case "kb.setLight": { var l = Arg<KeyboardLight>(a); return await hub.Kb(k => { k.SetLight(l); return k.Light(); }, Patient); }
            case "kb.colors": { var c = Arg<Dictionary<int, string>>(a); return await hub.Kb(k => { k.SetColors(c); return k.State(); }, Patient); }
            case "kb.keys":
            {
                var layers = Arg<Dictionary<int, Dictionary<int, uint>>>(a);
                return await hub.Kb(k => { foreach (var (l, c) in layers) k.SetKeys(l, c); return k.State(); }, Patient);
            }
            case "kb.macros": { var m = Arg<Macro[]>(a); return await hub.Kb(k => { k.SetMacros(m); return k.State(); }, Patient); }
            case "kb.restore": return await hub.Kb(k => { k.Restore(); return k.State(); }, Patient);
            default: throw new DeviceException($"Невідома команда {cmd}");
        }
    }

    // ── Заряд ──

    T Note<T>(string device, T state)
    {
        (int? p, bool c) = state switch
        {
            MouseState m => (m.Battery, m.Charging),
            HeadsetState h => (h.Battery, h.Charging),
            KeyboardState k => (k.Battery, k.Charging),
            KeyboardCharge k => (k.Battery, k.Charging),
            _ => (null, false),
        };
        if (p is { } v) charge[device] = (v, c); else charge.Remove(device);
        Show(device, p, c);
        return state;
    }

    static string Model(string d) => d switch { "mouse" => "G305", "head" => "G325", _ => "F75" };

    void Show(string device, int? percent, bool charging)
    {
        tray.Text = charge.Count == 0 ? "periphctl" : string.Join("\n", charge.Select(c => $"{Model(c.Key)}: {c.Value.Percent}%{(c.Value.Charging ? " ⚡" : "")}"));
        if (percent is not { } p) return;
        if (charging || p > cfg.LowBattery + 5) warned.Remove(device);
        // Один раз на розряд, а не щохвилини.
        else if (cfg.Notify && p <= cfg.LowBattery && warned.Add(device))
            tray.ShowBalloonTip(8000, $"{Model(device)}: лишилося {p}%", device == "mouse" ? "Час підготувати нову батарейку AA." : "Постав на зарядку.", Forms.ToolTipIcon.Info);
    }

    async Task CheckBattery()
    {
        if (checking) return;
        checking = true;
        try
        {
            // Сонний або вимкнений пристрій лишає останнє відоме значення.
            try { Send(new { @event = "mouse", data = Note("mouse", await hub.Mouse(m => m.State())) }); } catch (DeviceException) { }
            // Рідше за сон клавіатури, щоб запити не тримали її ввімкненою.
            if (Environment.TickCount64 >= kbNext)
            {
                kbNext = Environment.TickCount64 + 10 * 60_000;
                try { Send(new { @event = "charge", data = await hub.Kb(k => k.Charge()) is var c && c.Battery != null ? Note("kb", c) : c }); } catch (DeviceException) { }
            }
            try { Send(new { @event = "head", data = Note("head", await hub.Head(h => h.State())) }); } catch (DeviceException) { }
        }
        finally { checking = false; }
    }

    // ── Правила для програм ──

    async Task FollowFocus()
    {
        if (cfg.Rules.Length == 0 && dpiBefore == null) return;
        var exe = ForegroundExe();
        if (exe == null) return;
        var rule = cfg.Rules.FirstOrDefault(r => string.Equals(r.Exe, exe, StringComparison.OrdinalIgnoreCase));
        if (rule == active) return;
        focus.Stop();
        try
        {
            var before = dpiBefore;
            // DPI тимчасовий: пам'ять мишки правило не чіпає.
            var s = await hub.Mouse(m =>
            {
                var was = before ?? m.State().Dpi;
                m.SetDpi(rule?.Dpi ?? was);
                return (Was: was, State: m.State());
            });
            dpiBefore = rule == null ? null : s.Was;
            active = rule;
            Send(new { @event = "mouse", data = s.State });
        }
        catch (DeviceException) { /* мишка спить: спробуємо за секунду */ }
        finally { focus.Start(); }
    }

    static string? ForegroundExe()
    {
        GetWindowThreadProcessId(GetForegroundWindow(), out var pid);
        if (pid == 0) return null;
        try { using var p = Process.GetProcessById(pid); return p.ProcessName + ".exe"; }
        catch (Exception e) when (e is ArgumentException or InvalidOperationException) { return null; }
    }

    static bool Autostart
    {
        get { using var k = Registry.CurrentUser.OpenSubKey(RunKey); return k?.GetValue("periphctl") != null; }
        set
        {
            using var k = Registry.CurrentUser.CreateSubKey(RunKey);
            if (value) k.SetValue("periphctl", $"\"{Environment.ProcessPath}\" --tray");
            else k.DeleteValue("periphctl", false);
        }
    }

    [DllImport("dwmapi.dll")] static extern int DwmSetWindowAttribute(nint h, int a, ref int v, int n);
    [DllImport("user32.dll")] static extern nint GetForegroundWindow();
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(nint h, out int pid);
}
