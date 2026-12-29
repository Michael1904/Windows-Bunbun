namespace PeriphCtl;

public sealed record MouseState(int Dpi, int DpiMin, int DpiMax, int DpiStep, int Rate, int[] Rates, int? Battery, bool Charging, int Level, bool Onboard);

/// <summary>Налаштування в пам'яті мишки: діють на будь-якому ПК.</summary>
public sealed record MouseMemory(int[] Levels, int Default, int Shift, int Rate, string[] Buttons, bool Factory);

/// <summary>
/// Logitech G305, HID++ 2.0 через ресивер LIGHTSPEED (046d:c53f). Порт src/hidpp.rs з avana7399/periphctl: ті самі сектори, CRC і перечитування.
/// На Windows короткі (0x10) й довгі (0x11) звіти — окремі колекції, а мишка — пристрій №1 ресивера.
/// </summary>
public sealed class Mouse : IDisposable
{
    const byte SwId = 0x0a, Device = 0x01;
    const int Sector = 255, Buttons = 6, MaxLevels = 5, ButtonsAt = 32;
    const ushort UserProfile = 0x0001, RomProfile = 0x0101;
    const string LeftClick = "80010001";

    readonly HidPort longPort;
    readonly HidPort? shortPort;
    readonly Dictionary<ushort, byte> features = [];

    Mouse(HidPort l, HidPort? s) => (longPort, shortPort) = (l, s);

    static List<HidInfo> Interfaces() => HidPort.List(0x046d).Where(d => d.Pid == 0xc53f && d.UsagePage == 0xff00).ToList();

    public static bool Present() => Interfaces().Count > 0;

    public static Mouse Connect()
    {
        var all = Interfaces();
        var l = all.FirstOrDefault(d => d.InputLen == 20 && d.OutputLen == 20) ?? throw new DeviceException("Ресивер G305 не підключено");
        var s = all.FirstOrDefault(d => d.InputLen == 7);
        return new Mouse(HidPort.Open(l), s == null ? null : HidPort.Open(s));
    }

    public void Dispose() { longPort.Dispose(); shortPort?.Dispose(); }

    byte[] Request(byte index, byte func, params byte[] p)
    {
        longPort.Drain();
        shortPort?.Drain();
        var fn = (byte)(func << 4 | SwId);
        var msg = new byte[20];
        (msg[0], msg[1], msg[2], msg[3]) = (0x11, Device, index, fn);
        p.CopyTo(msg, 4);
        longPort.Write(msg);
        var until = Environment.TickCount64 + 1000;
        while (Environment.TickCount64 < until)
        {
            if (longPort.Read(8) is { Length: >= 20 } r && r[1] == Device)
            {
                if (r[2] == 0xff && r[3] == index && r[4] == fn) throw new DeviceException($"Мишка відхилила команду, код 0x{r[5]:x2}");
                if (r[2] == index && r[3] == fn) return r[4..20];
            }
            if (shortPort?.Read(0) is { Length: >= 7 } e && e[1] == Device && e[2] == 0x8f && e[3] == index && e[4] == fn)
                throw new AsleepException("Мишка спить або вимкнена. Поворуши нею.");
        }
        throw new AsleepException("Мишка спить або вимкнена. Поворуши нею.");
    }

    byte Feature(ushort id)
    {
        if (features.TryGetValue(id, out var i)) return i;
        byte[] r;
        // Перший запит часто лише будить мишку.
        try { r = Request(0, 0, (byte)(id >> 8), (byte)id); }
        catch (AsleepException) { r = Request(0, 0, (byte)(id >> 8), (byte)id); }
        return features[id] = r[0];
    }

    byte Need(ushort id, string what) => Feature(id) is var i && i != 0 ? i : throw new DeviceException($"Мишка не підтримує: {what}");
    byte Onboard => Need(0x8100, "власна пам'ять");

    public MouseState State()
    {
        var d = Need(0x2201, "DPI");
        var now = Request(d, 2, 0);
        var dpi = now[1] << 8 | now[2];
        if (dpi == 0) dpi = now[3] << 8 | now[4];
        var (min, max, step) = Range();
        var r = Need(0x8060, "частота");
        var mask = Request(r, 0)[0];
        var ms = Math.Max((byte)1, Request(r, 1)[0]);
        int? percent = null;
        var charging = false;
        if (Feature(0x1004) is var u and not 0)
        {
            var b = Request(u, 1);
            percent = b[0] is >= 1 and <= 100 ? b[0] : null;
            charging = b[2] is >= 1 and <= 3;
        }
        else if (Feature(0x1000) is var o and not 0)
        {
            var b = Request(o, 0);
            percent = b[0] is >= 1 and <= 100 ? b[0] : null;
            charging = b[2] is >= 1 and <= 4;
        }
        else if (Feature(0x1001) is var v and not 0)
        {
            var b = Request(v, 0);
            percent = FromVoltage(b[0] << 8 | b[1]);
            charging = (b[2] & 0x80) != 0;
        }
        var onboard = Request(Onboard, 2)[0] == 1;
        var level = Request(Onboard, 11)[0];
        return new(dpi, min, max, step, 1000 / ms, [.. Enumerable.Range(0, 8).Where(b => (mask >> b & 1) == 1).Select(b => 1000 / (b + 1))], percent, charging, level, onboard);
    }

    /// <summary>Приблизна крива однієї лужної AA під навантаженням.</summary>
    static int FromVoltage(int mv) => Math.Clamp((mv - 1000) * 100 / 550, 1, 100);

    (int, int, int) Range()
    {
        var r = Request(Need(0x2201, "DPI"), 1, 0);
        var (list, step) = (new List<int>(), 0);
        for (var i = 1; i + 1 < 16; i += 2)
        {
            var w = r[i] << 8 | r[i + 1];
            if (w == 0) break;
            if ((w & 0xe000) == 0xe000) step = w & 0x1fff; else list.Add(w);
        }
        return list.Count == 0 ? (200, 12000, 50) : (list.Min(), list.Max(), Math.Max(step, 1));
    }

    /// <summary>Режим «керує ПК» вимикає кнопку DPI, тому повертаємо мишку до власної пам'яті.</summary>
    public void UseOnboard()
    {
        if (Request(Onboard, 2)[0] != 1) Request(Onboard, 1, 1);
    }

    public void SetDpi(int dpi)
    {
        var (min, max, step) = Range();
        dpi = Math.Clamp((int)Math.Round((dpi - min) / (double)step) * step + min, min, max);
        Request(Need(0x2201, "DPI"), 3, 0, (byte)(dpi >> 8), (byte)dpi);
    }

    public void SetLevel(int level)
    {
        UseOnboard();
        Request(Onboard, 12, (byte)level);
    }

    byte[] ReadSector(ushort sector)
    {
        var o = new byte[Sector];
        for (var i = 0; i < Sector; i += 16)
        {
            // Далі за кінець сектора мишка читати відмовляється.
            var at = Math.Min(i, Sector - 16);
            Request(Onboard, 5, (byte)(sector >> 8), (byte)sector, 0, (byte)at).CopyTo(o, at);
        }
        return o;
    }

    void WriteSector(ushort sector, byte[] data)
    {
        Exception? last = null;
        // Збій посеред запису зсуває решту сектора, тож повторюємо лише від початку.
        for (var t = 0; t < 3; t++)
        {
            try
            {
                Request(Onboard, 6, (byte)(sector >> 8), (byte)sector, 0, 0, 0, Sector);
                foreach (var part in data.Chunk(16))
                {
                    var p = Enumerable.Repeat((byte)0xff, 16).ToArray();
                    part.CopyTo(p, 0);
                    Request(Onboard, 7, p);
                }
                Request(Onboard, 8);
                if (ReadSector(sector).SequenceEqual(data)) return;
                last = new DeviceException("записане не збіглося з прочитаним");
            }
            catch (DeviceException e) { last = e; }
        }
        throw new DeviceException($"Пам'ять мишки не записалася: {last?.Message}");
    }

    void Select(ushort sector) => Request(Onboard, 3, (byte)(sector >> 8), (byte)sector);

    (byte[] Raw, bool Factory) ReadRaw()
    {
        var now = Request(Onboard, 4);
        if ((now[0] << 8 | now[1]) == UserProfile && ReadSector(UserProfile) is var raw && Sealed(raw)) return (raw, false);
        return (ReadSector(RomProfile), true);
    }

    public byte[] ProfileBytes() => ReadRaw().Raw;

    public MouseMemory Memory()
    {
        var (raw, factory) = ReadRaw();
        return Parse(raw, factory);
    }

    public MouseMemory SetMemory(MouseMemory m)
    {
        var raw = Encode(m, ReadRaw().Raw);
        var dir = Enumerable.Repeat((byte)0xff, Sector).ToArray();
        new byte[] { 0, 1, 1, 0, 0xff, 0xff, 0, 0 }.CopyTo(dir, 0);
        Seal(dir);
        UseOnboard();
        var level = Request(Onboard, 11)[0];
        try
        {
            Backup();
            WriteSector(UserProfile, raw);
            if (!ReadSector(0).SequenceEqual(dir)) WriteSector(0, dir);
            Select(UserProfile);
        }
        catch
        {
            // Заводський профіль у ROM стерти неможливо: з ним мишка працює завжди.
            try { Select(RomProfile); } catch (DeviceException) { }
            throw;
        }
        Request(Onboard, 12, (byte)Math.Min(level, m.Levels.Length - 1));
        return Memory();
    }

    /// <summary>Копія того, що було в мишці до першого запису.</summary>
    void Backup() => Store.BackupOnce("g305-sectors.bin", () => [.. ReadSector(0), .. ReadSector(UserProfile)]);

    /// <summary>Повертає сектори, збережені до першого запису.</summary>
    public MouseMemory Restore()
    {
        var b = Store.ReadBackup("g305-sectors.bin") ?? throw new DeviceException("Копії ще немає: програма пам'яті мишки не змінювала");
        if (b.Length != Sector * 2) throw new DeviceException("Резервна копія пошкоджена");
        var (dir, profile) = (b[..Sector], b[Sector..]);
        // Без цілого профілю в копії мишка працювала за заводським.
        if (!Sealed(profile)) return Factory();
        UseOnboard();
        WriteSector(UserProfile, profile);
        if (Sealed(dir) && !ReadSector(0).SequenceEqual(dir)) WriteSector(0, dir);
        Select(UserProfile);
        return Memory();
    }

    public string Dump() => $"dir {Convert.ToHexStringLower(ReadSector(0))}\nuser {Convert.ToHexStringLower(ReadSector(UserProfile))}\nprofile {Convert.ToHexStringLower(Request(Onboard, 4))}";

    public MouseMemory Factory()
    {
        UseOnboard();
        Select(RomProfile);
        return Memory();
    }

    public static ushort Crc(ReadOnlySpan<byte> data)
    {
        ushort c = 0xffff;
        foreach (var b in data)
        {
            c ^= (ushort)(b << 8);
            for (var i = 0; i < 8; i++) c = (ushort)((c & 0x8000) != 0 ? c << 1 ^ 0x1021 : c << 1);
        }
        return c;
    }

    static void Seal(byte[] d)
    {
        var c = Crc(d.AsSpan(0, d.Length - 2));
        (d[^2], d[^1]) = ((byte)(c >> 8), (byte)c);
    }

    public static bool Sealed(byte[] d) => Crc(d.AsSpan(0, d.Length - 2)) == (d[^2] << 8 | d[^1]);

    public static MouseMemory Parse(byte[] raw, bool factory)
    {
        var levels = Enumerable.Range(0, MaxLevels).Select(i => raw[3 + i * 2] | raw[4 + i * 2] << 8).TakeWhile(d => d is not 0 and not 0xffff).ToArray();
        if (levels.Length == 0 || raw[0] is < 1 or > 8) throw new DeviceException("Пам'ять мишки має незнайомий вигляд");
        var last = levels.Length - 1;
        return new(levels, Math.Min(raw[1], last), Math.Min(raw[2], last), 1000 / raw[0],
            [.. Enumerable.Range(0, Buttons).Select(i => Convert.ToHexStringLower(raw, ButtonsAt + i * 4, 4))], factory);
    }

    public static byte[] Encode(MouseMemory m, byte[] old)
    {
        if (m.Levels.Length is < 1 or > MaxLevels || m.Default < 0 || m.Default >= m.Levels.Length || m.Shift < 0 || m.Shift >= m.Levels.Length || m.Levels.Any(d => d is < 200 or > 12000))
            throw new DeviceException("Рівнів DPI має бути від 1 до 5, від 200 до 12000");
        if (m.Buttons.Length != Buttons || !m.Buttons.Contains(LeftClick)) throw new DeviceException("Жодна кнопка не є лівою: мишкою не можна було б клацати");
        if (m.Rate is not (125 or 250 or 500 or 1000)) throw new DeviceException($"Частоти {m.Rate} Гц немає");
        var raw = (byte[])old.Clone();
        (raw[0], raw[1], raw[2]) = ((byte)(1000 / m.Rate), (byte)m.Default, (byte)m.Shift);
        for (var i = 0; i < MaxLevels; i++)
        {
            var d = i < m.Levels.Length ? m.Levels[i] : 0;
            (raw[3 + i * 2], raw[4 + i * 2]) = ((byte)d, (byte)(d >> 8));
        }
        for (var i = 0; i < Buttons; i++) Convert.FromHexString(m.Buttons[i]).AsSpan(0, 4).CopyTo(raw.AsSpan(ButtonsAt + i * 4));
        Seal(raw);
        return raw;
    }
}
