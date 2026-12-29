using System.Runtime.InteropServices;
using System.Text.Encodings.Web;
using System.Text.Json;

namespace Bunbun;

public static class Program
{
    public static readonly JsonSerializerOptions Json = new(JsonSerializerDefaults.Web) { Encoder = JavaScriptEncoder.UnsafeRelaxedJsonEscaping };

    [STAThread]
    public static int Main(string[] args)
    {
        if (args.Length == 0 || args[0].StartsWith("--")) return Run(args);
        // Програма віконна: щоб команди писали в термінал, з якого їх викликано.
        if (!Console.IsOutputRedirected) AttachConsole(-1);
        Console.OutputEncoding = System.Text.Encoding.UTF8;
        try
        {
            switch (args[0])
            {
                case "list":
                    foreach (var d in HidPort.List(0x046d, 0x258a, 0x3554)) Console.WriteLine($"{d.Vid:x4}:{d.Pid:x4} {d.UsagePage:x4}/{d.Usage:x4} in={d.InputLen} out={d.OutputLen} feat={d.FeatureLen}");
                    break;
                case "status":
                    Show("Мишка", () => { using var m = Mouse.Connect(); return m.State(); });
                    Show("Пам'ять мишки", () => { using var m = Mouse.Connect(); return m.Memory(); });
                    Show("Навушники", () => { using var h = Headset.Connect(); return h.State(); });
                    Show("Клавіатура", () => { using var k = Keyboard.Connect(); return k.Light(); });
                    break;
                case "kb-dump":
                    using (var k = Keyboard.Connect()) Console.WriteLine($"model {Convert.ToHexString(k.Model())} link {k.Link}\n{k.Dump()}");
                    break;
                case "self-test": SelfTest(); break;
                case "kb-restore":
                    Console.WriteLine("Якщо клавіатура спить, натисни на ній клавішу (чекаю до 9 хвилин)");
                    using (var k = Keyboard.Connect(540_000)) k.Restore();
                    Console.WriteLine("Клавіатуру повернуто до стану перед першою зміною");
                    break;
                case "mouse-dump":
                    using (var m = Mouse.Connect()) Console.WriteLine(m.Dump());
                    break;
                case "mouse-restore":
                    using (var m = Mouse.Connect()) m.Restore();
                    Console.WriteLine("Пам'ять мишки повернуто до стану перед першою зміною");
                    break;
                case "mouse-factory":
                    using (var m = Mouse.Connect()) m.Factory();
                    Console.WriteLine("Мишка працює за заводським профілем");
                    break;
                default:
                    Console.WriteLine("Bunbun [status | list | kb-dump | kb-restore | mouse-dump | mouse-restore | mouse-factory]\nБез команди відкриває вікно; --tray — одразу в трей.");
                    return args[0] is "help" ? 0 : 2;
            }
            return 0;
        }
        catch (DeviceException e)
        {
            Console.Error.WriteLine(e.Message);
            return 1;
        }
    }

    static void Show<T>(string name, Func<T> f)
    {
        try { Console.WriteLine($"{name}: {JsonSerializer.Serialize(f(), Json)}"); }
        catch (DeviceException e) { Console.WriteLine($"{name}: {e.Message}"); }
    }

    /// <summary>Кодеки без жодного запису: справжній профіль мишки й макроси туди й назад.</summary>
    static void SelfTest()
    {
        static void Check(string name, bool ok) => Console.WriteLine($"{(ok ? "ok  " : "FAIL")} {name}");
        using (var m = Mouse.Connect())
        {
            var raw = m.ProfileBytes();
            Check("CRC-16/CCITT-FALSE", Mouse.Crc("123456789"u8) == 0x29b1);
            var p = Mouse.Parse(raw, true);
            var same = Mouse.Encode(p, raw);
            // Заводський сектор контрольної суми не має, тож порівнюємо без неї.
            Check("профіль без змін дає ті самі байти", same[..^2].SequenceEqual(raw[..^2]) && Mouse.Sealed(same));
            var q = Mouse.Parse(Mouse.Encode(p with { Levels = [600, 1200], Default = 1, Shift = 0, Rate = 500 }, raw), false);
            Check("змінений профіль читається назад", q.Levels.SequenceEqual([600, 1200]) && q is { Default: 1, Shift: 0, Rate: 500 } && q.Buttons.SequenceEqual(p.Buttons));
        }
        Macro[] macros = [new("Тест", [new(4, true, 70000), new(4, false, 10)]), new("", [])];
        Check("макроси туди й назад", JsonSerializer.Serialize(Keyboard.DecodeMacros(Keyboard.EncodeMacros(macros))) == JsonSerializer.Serialize(macros));
        var w = new Dictionary<string, int>();
        var said = new[] { (50, false), (20, false), (19, false), (10, false), (9, false), (15, true), (18, false) }.Select(x => Tray.Warning(new Config(), w, "head", x.Item1, x.Item2));
        Check("нагадування: на 20%, ще раз на 10%, після зарядки знову", said.SequenceEqual([false, true, false, true, false, false, true]));
        Check("еквалайзер: " + Convert.ToHexStringLower(Headset.EncodeEq([.. Enumerable.Range(0, 10).Select(i => new EqBand(100 * (i + 1), 0, 0.688))])), true);
    }

    static string[] options = [];

    public static string? Option(string name) => Array.IndexOf(options, name) is >= 0 and var i && i + 1 < options.Length ? options[i + 1] : null;

    static int Run(string[] args)
    {
        options = args;
        // Знімок для розробки може йти поруч із відкритою програмою.
        var name = Option("--shot") == null ? "bunbun-window" : $"bunbun-shot-{Environment.ProcessId}";
        using var show = new EventWaitHandle(false, EventResetMode.AutoReset, name, out var first);
        if (!first)
        {
            // Другий запуск показує вже відкрите вікно; тихий автозапуск нічого не чіпає.
            if (!args.Contains("--tray")) show.Set();
            return 0;
        }
        Application.SetHighDpiMode(HighDpiMode.PerMonitorV2);
        Application.EnableVisualStyles();
        var ui = new WindowsFormsSynchronizationContext();
        SynchronizationContext.SetSynchronizationContext(ui);
        var tray = new Tray(args.Contains("--tray"));
        ThreadPool.RegisterWaitForSingleObject(show, (_, _) => ui.Post(_ => tray.Reveal(), null), null, -1, false);
        Application.Run(tray);
        return 0;
    }
    [DllImport("kernel32.dll")] static extern bool AttachConsole(int pid);
}
