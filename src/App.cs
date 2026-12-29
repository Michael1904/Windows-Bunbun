using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text.Json;
using Microsoft.Win32;
using Timer = System.Windows.Forms.Timer;

namespace Bunbun;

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

    public Task<T> Mouse<T>(Func<Mouse, T> f) => Locked(mouse, () => { using var m = Bunbun.Mouse.Connect(); return f(m); });
    public Task<T> Head<T>(Func<Headset, T> f) => Locked(head, () => { using var h = Headset.Connect(); return f(h); });
    public Task<T> Kb<T>(Func<Keyboard, T> f, int patience = 0) => Locked(kb, () => { using var k = Keyboard.Connect(patience); return f(k); });
}

/// <summary>Живе весь час: трей, нагадування про заряд, правила. Вікно з браузером існує, лише поки його видно.</summary>
public sealed class Tray : ApplicationContext
{
    const string RunKey = @"Software\Microsoft\Windows\CurrentVersion\Run";
    readonly Hub hub = new();
    readonly NotifyIcon icon = new();
    readonly Timer battery = new() { Interval = 60_000 }, focus = new() { Interval = 1000 }, unload = new() { Interval = 30_000 };
    readonly Dictionary<string, (int Percent, bool Charging)> charge = [];
    readonly Dictionary<string, int> warned = [];
    Config cfg = Config.Load();
    MainWindow? window;
    bool checking, told;
    /// <summary>DPI, який був до правила; null — правило не діє.</summary>
    int? dpiBefore;
    Rule? active;
    long kbNext, allNext;

    public Tray(bool hidden)
    {
        icon.Icon = Icon.ExtractAssociatedIcon(Environment.ProcessPath!);
        icon.Text = "Bunbun";
        icon.Visible = true;
        icon.MouseClick += (_, e) => { if (e.Button == MouseButtons.Left) Reveal(); };
        icon.BalloonTipClicked += (_, _) => Reveal();
        var menu = new ContextMenuStrip();
        menu.Items.Add("Відкрити", null, (_, _) => Reveal());
        menu.Items.Add("Вийти", null, (_, _) => Quit());
        icon.ContextMenuStrip = menu;
        battery.Tick += async (_, _) => await CheckBattery();
        focus.Tick += async (_, _) => await FollowFocus();
        unload.Tick += async (_, _) => await Unload();
        battery.Start();
        focus.Start();
        _ = CheckBattery();
        if (!hidden) Reveal();
    }

    bool Night => cfg.Theme == "night";

    public void Reveal()
    {
        unload.Stop();
        if (window == null)
        {
            window = new MainWindow(this);
            window.Tint(Night);
            window.FormClosing += (_, e) =>
            {
                if (e.CloseReason != CloseReason.UserClosing) return;
                // Хрестик ховає в трей: звідти працюють нагадування й правила.
                e.Cancel = true;
                window?.Hide();
                unload.Start();
                if (!told) icon.ShowBalloonTip(5000, "Bunbun лишається в треї", "Щоб закрити зовсім, вибери «Вийти» в меню іконки.", ToolTipIcon.None);
                told = true;
            };
        }
        window.Show();
        if (window.WindowState == FormWindowState.Minimized) window.WindowState = FormWindowState.Normal;
        window.Activate();
    }

    /// <summary>Сховане вікно за пів хвилини закриваємо разом із браузером, якщо в ньому немає незаписаних змін.</summary>
    async Task Unload()
    {
        if (window is not { Visible: false } w || await w.HasDrafts() || w.Visible || window != w) return;
        unload.Stop();
        window = null;
        w.Dispose();
        GC.Collect(2, GCCollectionMode.Aggressive, true, true);
        GC.WaitForPendingFinalizers();
        GC.Collect(2, GCCollectionMode.Aggressive, true, true);
    }

    public void Quit()
    {
        icon.Visible = false;
        icon.Dispose();
        window?.Dispose();
        ExitThread();
    }

    static T Arg<T>(JsonElement a) => a.Deserialize<T>(Program.Json) ?? throw new DeviceException("Порожній запит");

    /// <summary>Стільки зміна чекає, поки людина розбудить клавіатуру.</summary>
    const int Patient = 20_000;

    public async Task<object?> Handle(string cmd, JsonElement a)
    {
        static object? Do(Action f) { f(); return null; }
        switch (cmd)
        {
            case "app.info": return new { config = cfg, ghub = Process.GetProcessesByName("lghub_agent").Length > 0, autostart = Autostart, backup = Store.ReadBackup("f75-backup.bin") != null, mouseBackup = Store.ReadBackup("g305-sectors.bin") != null };
            case "app.config":
                var was = cfg;
                cfg = Arg<Config>(a);
                cfg.Save();
                window?.Tint(Night);
                if ((was.Notify, was.LowBattery) != (cfg.Notify, cfg.LowBattery)) warned.Clear();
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
        icon.Text = charge.Count == 0 ? "Bunbun" : string.Join("\n", charge.Select(x => $"{Model(x.Key)}: {x.Value.Percent}%{(x.Value.Charging ? " ⚡" : "")}"));
        if (p is { } now && Warning(cfg, warned, device, now, c))
            icon.ShowBalloonTip(8000, $"{Model(device)}: лишилося {now}%", device == "mouse" ? "Час підготувати нову батарейку AA." : "Постав на зарядку.", now <= cfg.LowBattery / 2 ? ToolTipIcon.Warning : ToolTipIcon.Info);
        return state;
    }

    static string Model(string d) => d switch { "mouse" => "G305", "head" => "G325", _ => "F75" };

    /// <summary>Чи час нагадати: раз на порозі й ще раз на його половині, а не щохвилини. warned — рівень останнього нагадування.</summary>
    public static bool Warning(Config cfg, Dictionary<string, int> warned, string device, int percent, bool charging)
    {
        if (charging || percent > cfg.LowBattery + 5) { warned.Remove(device); return false; }
        if (!cfg.Notify || percent > cfg.LowBattery) return false;
        var level = percent <= cfg.LowBattery / 2 ? 2 : 1;
        if (warned.GetValueOrDefault(device) >= level) return false;
        warned[device] = level;
        return true;
    }

    async Task CheckBattery()
    {
        // Без вікна вистачає рази на п'ять хвилин.
        if (checking || window is not { Visible: true } && Environment.TickCount64 < allNext) return;
        checking = true;
        allNext = Environment.TickCount64 + 5 * 60_000 - 5000;
        try
        {
            // Сонний або вимкнений пристрій лишає останнє відоме значення.
            try { var s = Note("mouse", await hub.Mouse(m => m.State())); window?.Send(new { @event = "mouse", data = s }); } catch (DeviceException) { }
            if (Environment.TickCount64 >= kbNext)
            {
                // Рідше за сон клавіатури, щоб запити не тримали її ввімкненою.
                kbNext = Environment.TickCount64 + 10 * 60_000 - 5000;
                try
                {
                    var c = await hub.Kb(k => k.Charge());
                    if (c.Battery != null) Note("kb", c);
                    window?.Send(new { @event = "charge", data = c });
                }
                catch (DeviceException) { }
            }
            try { var s = Note("head", await hub.Head(h => h.State())); window?.Send(new { @event = "head", data = s }); } catch (DeviceException) { }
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
            window?.Send(new { @event = "mouse", data = s.State });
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
        get { using var k = Registry.CurrentUser.OpenSubKey(RunKey); return k?.GetValue("Bunbun") != null; }
        set
        {
            using var k = Registry.CurrentUser.CreateSubKey(RunKey);
            if (value) k.SetValue("Bunbun", $"\"{Environment.ProcessPath}\" --tray");
            else k.DeleteValue("Bunbun", false);
        }
    }

    [DllImport("user32.dll")] static extern nint GetForegroundWindow();
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(nint h, out int pid);
}