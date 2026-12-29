namespace PeriphCtl;

public sealed record EffectParams(int Brightness, int Speed, int Slot, bool Reverse);
public sealed record Strip(int Mode, int Color, int Brightness, int Speed);

/// <summary>Підсвітка й поведінка. Color — колір поточного слота, "#rrggbb"; Slot 7 — різнобарвний.</summary>
public sealed record KeyboardLight(int Effect, int Brightness, int Speed, int Slot, bool Reverse, string Color, Strip Strip, int Sleep, int Debounce);

public sealed record KeyboardCharge(string Link, int? Battery, bool Charging);
public sealed record MacroStep(int Key, bool Down, int Delay);
public sealed record Macro(string Name, MacroStep[] Steps);

public sealed record KeyboardState(KeyboardLight Light, string Link, int? Battery, bool Charging, Dictionary<int, EffectParams> Effects, string[][] Palette,
    Dictionary<int, string> Colors, uint[] Base, uint[] Fn, Macro[]? Macros);

/// <summary>
/// AULA F75: кабель 258a:010c (feature-звіти 0x06 по 520 байтів), приймач 2.4 ГГц 3554:fa09 і Bluetooth 3554:fa07 (звіти 0x13 по 20).
/// Протокол: marcoslor/Aula-F87-Controller, docs/PROTOCOL.md (MIT). Блоки читаються назад, тож кожен запис перевіряємо.
/// Перепрошивки тут навмисно немає; команд поза цією таблицею не надсилаємо.
/// </summary>
public sealed class Keyboard : IDisposable
{
    public const int Keys = 126, PerKey = 0x15, Rainbow = 7, MaxBrightness = 9;
    const int ConfigSize = 128, PaletteSize = 512, MatrixSize = 512, ColorsSize = 384, MacroBlock = 512, MacroMax = 4096;

    /// <summary>Команда по кабелю й по радіо; читання — той самий номер із бітом 7 або 6.</summary>
    enum Block { Matrix, Colors, Macros, Config, Palette }
    static byte Wired(Block b) => b switch { Block.Matrix => 3, Block.Config => 4, Block.Macros => 5, Block.Colors => 6, _ => 0x0a };
    static byte Radio(Block b) => b switch { Block.Matrix => 1, Block.Colors => 2, Block.Macros => 3, Block.Config => 4, _ => 9 };
    static int Size(Block b) => b switch { Block.Config => ConfigSize, Block.Colors => ColorsSize, _ => 512 };

    readonly HidPort port;
    public string Link { get; }
    bool Cable => Link == "usb";

    Keyboard(HidPort p, string link) => (port, Link) = (p, link);

    static (HidInfo Info, string Link)? Find()
    {
        var all = HidPort.List(0x258a, 0x3554);
        if (all.FirstOrDefault(d => d is { Vid: 0x258a, Pid: 0x010c, UsagePage: 0xff00, Usage: 1, FeatureLen: >= 520 }) is { } w) return (w, "usb");
        if (all.FirstOrDefault(d => d is { Vid: 0x3554, Pid: 0xfa09, UsagePage: 0xff02 }) is { } r) return (r, "2.4");
        if (all.FirstOrDefault(d => d is { Vid: 0x3554, Pid: 0xfa07, UsagePage: 0xff02 }) is { } b) return (b, "bt");
        return null;
    }

    public static bool Present() => Find() != null;

    public static Keyboard Connect(int patience = 0)
    {
        var f = Find() ?? throw new DeviceException("Клавіатуру AULA F75 не знайдено");
        var k = new Keyboard(HidPort.Open(f.Info), f.Link) { Patience = patience };
        try { k.Identify(); }
        catch { k.Dispose(); throw; }
        return k;
    }

    public void Dispose() => port.Dispose();

    /// <summary>Інші клавіатури мають ті самі USB-номери, але інші таблиці: у них нічого не пишемо.</summary>
    void Identify()
    {
        var m = Model();
        if (m.Length < 6 || m[0] != 3 || m[4] != 0 || m[5] is not (0xcd or 0xe1)) throw new DeviceException($"Це не AULA F75 (модель {Convert.ToHexString(m)}), нічого не змінюю");
    }

    public byte[] Model() => Cable ? WiredRead(0x82, 1, 6) : Awake(() => RadioRead(0x05, 0, 6));

    // ── Обмін ──

    static byte[] WiredPacket(byte cmd, byte arg, int len, byte[]? data)
    {
        var p = new byte[520];
        (p[0], p[1], p[2], p[4], p[6], p[7]) = (0x06, cmd, arg, 1, (byte)len, (byte)(len >> 8));
        data?.CopyTo(p, 8);
        return p;
    }

    byte[] WiredRead(byte cmd, byte arg, int size) => Retry(() =>
    {
        Thread.Sleep(20);
        port.SetFeature(WiredPacket(cmd, arg, size, null));
        Thread.Sleep(20);
        var r = port.GetFeature(0x06, 520);
        // Інша команда у відповіді означає, що між нами втрутилася інша програма.
        if (r[1] != cmd) throw new DeviceException("Клавіатура відповіла на чужий запит. Закрий програму AULA й спробуй ще раз.");
        return r[8..(8 + size)];
    });

    static T Retry<T>(Func<T> f)
    {
        for (var i = 1; ; i++)
        {
            try { return f(); }
            catch (DeviceException) when (i < 3) { Thread.Sleep(70); }
        }
    }

    static byte[] Frame(byte cmd, int count, int index, int arg, ReadOnlySpan<byte> data)
    {
        var f = new byte[20];
        (f[0], f[1], f[2], f[3], f[4]) = (0x13, cmd, (byte)count, (byte)index, (byte)(arg << 4 | data.Length));
        data.CopyTo(f.AsSpan(5));
        f[19] = Sum(f);
        return f;
    }

    static byte Sum(byte[] f) => (byte)f.Take(19).Sum(b => b);

    byte[]? RadioReceive(byte cmd, int timeout)
    {
        var until = Environment.TickCount64 + timeout;
        while (Environment.TickCount64 < until)
            if (port.Read((int)Math.Max(1, until - Environment.TickCount64)) is { Length: >= 20 } f && f[0] == 0x13 && f[1] == cmd && Sum(f) == f[19]) return f;
        return null;
    }

    static AsleepException Asleep() => new("Клавіатура спить. Натисни на ній будь-яку клавішу.");

    byte[] RadioRead(byte cmd, byte arg, int size)
    {
        // Пакети складаємо за номером: приймач часом повторює їх, а Bluetooth губить.
        byte[]?[]? parts = null;
        var silent = 0;
        for (var t = 0; t < (Link == "bt" ? 40 : 25) && (parts == null || parts.Contains(null)); t++)
        {
            var heard = false;
            Thread.Sleep(15);
            port.Drain();
            for (var i = 0; i < (Link == "bt" ? 10 : 1); i++) port.Write(Frame(cmd, 1, 0, arg, []));
            while (RadioReceive(cmd, 300) is { } f)
            {
                heard = true;
                parts ??= new byte[f[2] & 0x7f][];
                if (f[3] < parts.Length && (f[2] & 0x7f) == parts.Length && f[4] >> 4 == arg) parts[f[3]] = f[5..(5 + Math.Min(f[4] & 15, 14))];
                if (Link != "bt" && !parts.Contains(null)) break;
            }
            // Без натискань клавіатура дрімає й відповідає через раз; довга тиша — уже сон.
            silent = heard ? 0 : silent + 1;
            if (silent >= 12) throw Asleep();
        }
        if (parts == null) throw Asleep();
        if (parts.Contains(null)) throw new DeviceException("Частина відповіді клавіатури загубилася, спробуй ближче до приймача");
        var all = parts.SelectMany(p => p!).ToArray();
        return all.Length > size ? all[..size] : all;
    }

    void RadioWrite(byte cmd, byte arg, byte[] data)
    {
        var chunks = data.Chunk(14).ToArray();
        for (var i = 0; i < chunks.Length; i++)
        {
            var f = Frame(cmd, chunks.Length, i, arg, chunks[i]);
            var ok = false;
            for (var t = 0; t < 14 && !ok; t++)
            {
                Thread.Sleep(15);
                port.Drain();
                port.Write(f);
                ok = RadioReceive(cmd, 250) is { } e && e[3] == i && (e[2] & 0x80) == 0;
            }
            if (!ok) throw Asleep();
        }
    }

    /// <summary>Скільки чекати на сонну клавіатуру; нуль — здаватися одразу. Зміни чекають, фонове читання ні.</summary>
    public int Patience { get; set; }

    /// <summary>Сонна клавіатура мовчить і губить розпочатий блок, тож чекаємо її й починаємо блок спочатку.</summary>
    T Awake<T>(Func<T> f)
    {
        var until = Environment.TickCount64 + Patience;
        while (true)
        {
            try { return f(); }
            catch (AsleepException) when (Environment.TickCount64 < until)
            {
                while (Environment.TickCount64 < until)
                {
                    port.Drain();
                    port.Write(Frame(0x05, 1, 0, 0, []));
                    if (RadioReceive(0x05, 400) != null) break;
                }
                Thread.Sleep(150);
            }
        }
    }

    byte[] Read(Block b, int arg = 0)
    {
        var size = Size(b);
        var got = Cable ? WiredRead((byte)(Wired(b) | 0x80), (byte)arg, size) : Awake(() => RadioRead((byte)(Radio(b) | 0x40), (byte)arg, size));
        // По радіо невикористаного кінця блоку клавіатура не надсилає.
        var full = new byte[size];
        got.CopyTo(full, 0);
        return full;
    }

    void Write(Block b, int arg, byte[] data)
    {
        if (!Cable) { Awake(() => { RadioWrite(Radio(b), (byte)arg, data); return true; }); return; }
        Retry(() =>
        {
            Thread.Sleep(20);
            port.SetFeature(WiredPacket(Wired(b), (byte)arg, data.Length, data));
            return true;
        });
        Thread.Sleep(b == Block.Macros ? 120 : 60);
    }

    /// <summary>Записати й переконатися, що перші used байтів справді там.</summary>
    void WriteChecked(Block b, int arg, byte[] data, int used)
    {
        for (var t = 0; ; t++)
        {
            Write(b, arg, data);
            if (Read(b, arg).AsSpan(0, used).SequenceEqual(data.AsSpan(0, used))) return;
            if (t == 2) throw new DeviceException("Клавіатура не зберегла зміни, спробуй ще раз");
        }
    }

    /// <summary>Перевіряємо лише змінені байти: решту клавіатура може міняти сама.</summary>
    void WriteConfig(byte[] old, byte[] want)
    {
        if (old.SequenceEqual(want)) return;
        for (var t = 0; ; t++)
        {
            Write(Block.Config, 0, want);
            var now = ReadConfig();
            if (Enumerable.Range(0, ConfigSize).All(i => want[i] == old[i] || now[i] == want[i])) return;
            if (t == 2) throw new DeviceException("Клавіатура не зберегла налаштування, спробуй ще раз");
        }
    }

    // ── Налаштування ──

    static bool Valid(byte[] c) => c.Length == ConfigSize && c[0x7e] == 0x5a && c[0x7f] == 0xa5 && c[3] < 5 && c[0x0a] <= PerKey;

    byte[] ReadConfig()
    {
        for (var i = 0; i < 3; i++)
            if (Read(Block.Config) is var c && Valid(c)) return c;
        throw new DeviceException("Налаштування клавіатури мають незнайомий вигляд, нічого не записую");
    }

    static int EffectOf(byte[] c) => c[9] != 0 ? PerKey : c[0x0a];

    static EffectParams ParamsOf(byte[] c, int e)
    {
        if (e == PerKey) return new(Math.Min((int)c[0x75 + (c[0x0b] & 7)], MaxBrightness), 0, Rainbow, false);
        if (e is < 1 or > 20) return new(0, 0, Rainbow, false);
        var at = 0x3a + (e - 1) * 2;
        return new(Math.Min(c[at] & 0x1f, MaxBrightness), Math.Min(c[at + 1] >> 4, 4), c[at + 1] & 7, (c[at] & 0x80) != 0);
    }

    static string Hex(byte[] b, int at) => $"#{b[at]:x2}{b[at + 1]:x2}{b[at + 2]:x2}";

    public static byte[] Rgb(string s) =>
        s.Length == 7 && s[0] == '#' && int.TryParse(s.AsSpan(1), System.Globalization.NumberStyles.HexNumber, null, out var v) ? [(byte)(v >> 16), (byte)(v >> 8), (byte)v] : throw new DeviceException($"Незрозумілий колір {s}");

    static KeyboardLight LightOf(byte[] c, byte[] pal)
    {
        var e = EffectOf(c);
        var p = ParamsOf(c, e);
        var color = e is >= 1 and <= 20 && p.Slot < Rainbow ? Hex(pal, e * 21 + p.Slot * 3) : "#ffffff";
        return new(e, p.Brightness, p.Speed, p.Slot, p.Reverse, color, new(c[0x12] > 4 ? 0 : c[0x12], Math.Min((int)c[0x13], 6), Math.Min((int)c[0x14], 4), Math.Min((int)c[0x15], 2)), c[0x18] * 30, c[3] + 1);
    }

    /// <summary>Заряд є лише по радіо: на запит кабелем клавіатура його не каже.</summary>
    public KeyboardCharge Charge()
    {
        if (Cable) return new(Link, null, false);
        try { return RadioRead(0x4a, 0, 14) is { Length: > 1 } b && b[0] <= 100 ? new(Link, b[0], (b[1] & 0x11) != 0) : new(Link, null, false); }
        catch (DeviceException) { return new(Link, null, false); }
    }

    public KeyboardState State()
    {
        var c = ReadConfig();
        var pal = Read(Block.Palette);
        var colors = Read(Block.Colors, c[0x0b] & 7);
        var charge = Charge();
        Macro[]? macros;
        try { macros = ReadMacros(); }
        catch (DeviceException) { macros = null; }
        return new(LightOf(c, pal), Link, charge.Battery, charge.Charging, Enumerable.Range(1, 20).ToDictionary(e => e, e => ParamsOf(c, e)),
            [.. Enumerable.Range(0, 21).Select(e => Enumerable.Range(0, 7).Select(s => Hex(pal, e * 21 + s * 3)).ToArray())],
            Enumerable.Range(0, Keys).Where(i => (colors[i] | colors[Keys + i] | colors[Keys * 2 + i]) != 0).ToDictionary(i => i, i => $"#{colors[i]:x2}{colors[Keys + i]:x2}{colors[Keys * 2 + i]:x2}"),
            Codes(Read(Block.Matrix)), Codes(Read(Block.Matrix, 1)), macros);
    }

    /// <summary>Лише підсвітка: швидко, для стеження за Fn-сполученнями.</summary>
    public KeyboardLight Light() => LightOf(ReadConfig(), Read(Block.Palette));

    static uint[] Codes(byte[] m) => [.. Enumerable.Range(0, Keys).Select(i => (uint)(m[i * 4] << 24 | m[i * 4 + 1] << 16 | m[i * 4 + 2] << 8 | m[i * 4 + 3]))];

    public void SetLight(KeyboardLight l)
    {
        Backup();
        if (l.Effect is < 0 or > 20 and not PerKey) throw new DeviceException("Такого ефекту немає");
        var old = ReadConfig();
        // Усе, чого не розуміємо, повертається клавіатурі таким самим.
        var c = (byte[])old.Clone();
        c[0x0a] = (byte)l.Effect;
        c[9] = (byte)(l.Effect == PerKey ? 1 : 0);
        var bright = (byte)Math.Clamp(l.Brightness, 0, MaxBrightness);
        if (l.Effect == PerKey) c[0x75 + (c[0x0b] & 7)] = bright;
        else if (l.Effect > 0)
        {
            var at = 0x3a + (l.Effect - 1) * 2;
            c[at] = (byte)(bright | (l.Reverse ? 0x80 : 0));
            c[at + 1] = (byte)(Math.Clamp(l.Speed, 0, 4) << 4 | Math.Clamp(l.Slot, 0, 7));
        }
        (c[0x12], c[0x13], c[0x14], c[0x15]) = ((byte)Math.Clamp(l.Strip.Mode, 0, 4), (byte)Math.Clamp(l.Strip.Color, 0, 6), (byte)Math.Clamp(l.Strip.Brightness, 0, 4), (byte)Math.Clamp(l.Strip.Speed, 0, 2));
        c[0x18] = (byte)Math.Clamp(l.Sleep / 30, 0, 255);
        c[3] = (byte)(Math.Clamp(l.Debounce, 1, 5) - 1);
        WriteConfig(old, c);
        if (l.Effect is >= 1 and <= 20 && l.Slot < Rainbow)
        {
            var pal = Read(Block.Palette);
            var rgb = Rgb(l.Color);
            var at = l.Effect * 21 + l.Slot * 3;
            if (pal.AsSpan(at, 3).SequenceEqual(rgb)) return;
            rgb.CopyTo(pal, at);
            (pal[0x1fa], pal[0x1fb]) = (0x5a, 0xa5);
            WriteChecked(Block.Palette, 0, pal, 441);
        }
    }

    public void SetColors(Dictionary<int, string> colors)
    {
        Backup();
        var b = new byte[ColorsSize];
        foreach (var (i, s) in colors)
        {
            if (i is < 0 or >= Keys) continue;
            var c = Rgb(s);
            (b[i], b[Keys + i], b[Keys * 2 + i]) = (c[0], c[1], c[2]);
        }
        WriteChecked(Block.Colors, ReadConfig()[0x0b] & 7, b, Keys * 3);
        var old = ReadConfig();
        if (EffectOf(old) == PerKey) return;
        var cfg = (byte[])old.Clone();
        (cfg[9], cfg[0x0a]) = (1, PerKey);
        WriteConfig(old, cfg);
    }

    /// <summary>Призначення: лише перелічені клавіші, решта лишається, як прочитано.</summary>
    public void SetKeys(int layer, Dictionary<int, uint> codes)
    {
        if (layer is not (0 or 1)) throw new DeviceException("Такого шару немає");
        Backup();
        var m = Read(Block.Matrix, layer);
        if (layer == 0 && Codes(m).All(c => c == 0)) throw new DeviceException("Таблиця клавіш прочиталася порожньою, нічого не записую");
        foreach (var (i, code) in codes)
        {
            if (i is < 0 or >= Keys) continue;
            for (var k = 0; k < 4; k++) m[i * 4 + k] = (byte)(code >> (24 - 8 * k));
        }
        if (layer == 0 && !Codes(m).Contains(0x0d000000u)) throw new DeviceException("Хоч одна клавіша має лишитися Fn, інакше втратиш другий шар");
        (m[0x1fe], m[0x1ff]) = (0x5a, 0xa5);
        WriteChecked(Block.Matrix, layer, m, Keys * 4);
    }

    // ── Макроси ──

    byte[] ReadMacroBytes()
    {
        var all = Read(Block.Macros).ToList();
        var dir = all[0] | all[1] << 8;
        if (dir == 0) return [];
        if (dir % 4 != 0 || dir > MacroBlock) throw new DeviceException("Макроси мають незнайомий вигляд");
        var end = 0;
        for (var i = 0; i < dir; i += 4) end = Math.Max(end, (all[i] | all[i + 1] << 8) + (all[i + 2] | all[i + 3] << 8));
        if (end > MacroMax) throw new DeviceException("Макроси мають незнайомий вигляд");
        for (var b = 1; all.Count < end; b++) all.AddRange(Read(Block.Macros, b));
        return [.. all.Take(end)];
    }

    Macro[] ReadMacros() => DecodeMacros(ReadMacroBytes());

    public static Macro[] DecodeMacros(byte[] b)
    {
        if (b.Length == 0) return [];
        var list = new List<Macro>();
        for (var i = 0; i < (b[0] | b[1] << 8); i += 4)
        {
            var at = b[i] | b[i + 1] << 8;
            var end = at + (b[i + 2] | b[i + 3] << 8);
            var ev = at + 1 + b[at];
            if (ev > end || end > b.Length || (end - ev) % 4 != 0) throw new DeviceException("Макроси мають незнайомий вигляд");
            var steps = new List<MacroStep>();
            for (var e = ev; e < end; e += 4)
            {
                // Редактор знає лише клавіші; чужий макрос із рухами мишки не псуємо.
                if ((b[e] >> 4 & 7) != 1) throw new DeviceException("Макрос має кроки, яких редактор не знає");
                steps.Add(new(b[e + 3], (b[e] & 0x80) == 0, (b[e] & 15) << 16 | b[e + 1] << 8 | b[e + 2]));
            }
            list.Add(new(System.Text.Encoding.Unicode.GetString(b, at + 1, b[at]), [.. steps]));
        }
        return [.. list];
    }

    public static byte[] EncodeMacros(Macro[] macros)
    {
        var bodies = macros.Select(m =>
        {
            var name = System.Text.Encoding.Unicode.GetBytes(m.Name.Length > 30 ? m.Name[..30] : m.Name);
            return (byte[])[(byte)name.Length, .. name, .. m.Steps.SelectMany(s =>
            {
                var d = Math.Clamp(s.Delay, 0, 0xfffff);
                return new[] { (byte)((s.Down ? 0 : 0x80) | 0x10 | d >> 16), (byte)(d >> 8), (byte)d, (byte)s.Key };
            })];
        }).ToArray();
        var at = macros.Length * 4;
        var o = new List<byte>();
        foreach (var b in bodies)
        {
            o.AddRange([(byte)at, (byte)(at >> 8), (byte)b.Length, (byte)(b.Length >> 8)]);
            at += b.Length;
        }
        foreach (var b in bodies) o.AddRange(b);
        if (o.Count > MacroMax || macros.Length > 100) throw new DeviceException($"Макроси не вміщаються: {o.Count} байтів із {MacroMax}");
        return [.. o];
    }

    public void SetMacros(Macro[] macros)
    {
        Backup();
        ReadMacros(); // Чужий формат кине помилку ще до запису.
        var data = macros.Length == 0 ? new byte[MacroBlock] : EncodeMacros(macros);
        for (var i = 0; i * MacroBlock < data.Length; i++)
        {
            var part = data.Skip(i * MacroBlock).Take(MacroBlock).ToArray();
            WriteChecked(Block.Macros, i, part, part.Length);
        }
    }

    // ── Копія й відновлення ──

    /// <summary>До першої зміни зберігає все, що є в клавіатурі.</summary>
    void Backup() => Store.BackupOnce("f75-backup.bin", () => [.. ReadConfig(), .. Read(Block.Palette), .. Read(Block.Colors), .. Read(Block.Matrix), .. Read(Block.Matrix, 1), .. ReadMacroBytes()]);

    public void Restore()
    {
        var b = Store.ReadBackup("f75-backup.bin") ?? throw new DeviceException("Копії ще немає: програма нічого не змінювала");
        const int fixedPart = ConfigSize + PaletteSize + ColorsSize + MatrixSize * 2;
        if (b.Length < fixedPart || !Valid(b[..ConfigSize])) throw new DeviceException("Резервна копія пошкоджена");
        var at = ConfigSize;
        byte[] Take(int n) { at += n; return b[(at - n)..at]; }
        var (pal, col, m0, m1) = (Take(PaletteSize), Take(ColorsSize), Take(MatrixSize), Take(MatrixSize));
        foreach (var (m, i) in new[] { (m0, 0), (m1, 1) })
        {
            (m[0x1fe], m[0x1ff]) = (0x5a, 0xa5);
            WriteChecked(Block.Matrix, i, m, Keys * 4);
        }
        var macros = at < b.Length ? b[at..] : new byte[MacroBlock];
        for (var i = 0; i * MacroBlock < macros.Length; i++)
        {
            var part = macros.Skip(i * MacroBlock).Take(MacroBlock).ToArray();
            WriteChecked(Block.Macros, i, part, part.Length);
        }
        // Байт з'єднання лишаємо поточним.
        var c = b[..ConfigSize];
        var now = ReadConfig();
        (c[0x0c], c[0x0e]) = (now[0x0c], now[0x0e]);
        WriteConfig(now, c);
        (pal[0x1fa], pal[0x1fb]) = (0x5a, 0xa5);
        WriteChecked(Block.Palette, 0, pal, 441);
        WriteChecked(Block.Colors, c[0x0b] & 7, col, Keys * 3);
    }

    public string Dump() => string.Join("\n", new[] { ("config", ReadConfig()), ("palette", Read(Block.Palette)), ("colors", Read(Block.Colors)), ("base", Read(Block.Matrix)), ("fn", Read(Block.Matrix, 1)), ("macros", Read(Block.Macros)) }
        .Select(p => $"{p.Item1}:\n" + string.Join("\n", p.Item2.Chunk(32).Select((r, i) => $"  {i * 32:x3} {Convert.ToHexStringLower(r)}").Where(s => s[6..].Any(ch => ch is not '0' and not ' ')))));
}
