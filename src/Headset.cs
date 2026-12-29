namespace PeriphCtl;

public sealed record EqBand(int Freq, double Gain, double Q);

/// <summary>null у полі — навушники цього не повідомили.</summary>
public sealed record HeadsetState(int? Battery, bool Charging, int? Sidetone, int? Sleep, bool? NoiseReduction, bool? Limiter);

/// <summary>
/// Logitech G325 LIGHTSPEED (046d:0b21), протокол Centurion: кадри 50 23, навушники — за «мостом» донгла.
/// Формат перевірено спільнотою HeadsetControl на справжніх G325.
/// </summary>
public sealed class Headset : IDisposable
{
    const byte SwId = 0x01;
    const ushort BatteryId = 0x0104, SleepId = 0x0108, EqId = 0x020d, NoiseId = 0x0602, SidetoneId = 0x0604, LimiterId = 0x060d;
    public const int Bands = 10;

    readonly HidPort port;
    readonly Dictionary<ushort, byte> features = [];
    byte bridge;

    Headset(HidPort p) => port = p;

    static HidInfo? Find() => HidPort.List(0x046d).FirstOrDefault(d => d.Pid == 0x0b21 && d.UsagePage == 0xffa0 && d.Usage == 1);
    public static bool Present() => Find() != null;
    public static Headset Connect() => new(HidPort.Open(Find() ?? throw new DeviceException("Донгл G325 не підключено")));
    public void Dispose() => port.Dispose();

    void Send(byte[] payload, byte flags = 0)
    {
        var f = new byte[64];
        (f[0], f[1], f[2], f[3]) = (0x50, 0x23, (byte)(payload.Length + 1), flags);
        payload.CopyTo(f, 4);
        port.Write(f);
    }

    byte[]? Receive(long until)
    {
        while (Environment.TickCount64 < until)
        {
            if (port.Read((int)Math.Max(1, until - Environment.TickCount64)) is not { Length: > 5 } r || r[0] != 0x50 || r[1] != 0x23) continue;
            var n = r[2];
            if (n > 1 && n + 3 <= r.Length) return r[4..(3 + n)];
        }
        return null;
    }

    byte[] Direct(byte index, byte func, params byte[] p)
    {
        port.Drain();
        Send([index, (byte)(func | SwId), .. p]);
        var until = Environment.TickCount64 + 1000;
        while (Receive(until) is { } r)
            if (r.Length >= 2 && r[0] == index && r[1] == (func | SwId)) return r[2..];
        throw new DeviceException("Донгл G325 не відповідає");
    }

    static AsleepException Off() => new("Навушники вимкнені або поза зоною");

    /// <summary>Запит до самих навушників крізь донгл.</summary>
    byte[] Bridge(byte index, byte func, params byte[] p)
    {
        if (bridge == 0)
        {
            bridge = Direct(0, 0, 0x00, 0x03)[0];
            if (bridge == 0) throw new DeviceException("Донгл G325 має незнайомий вигляд");
        }
        byte[] sub = [0, index, (byte)(func | SwId), .. p];
        byte[] head = [bridge, 0x10 | SwId, (byte)(sub.Length >> 8 & 0x0f), (byte)sub.Length];
        port.Drain();
        // Перший кадр несе 56 байтів, наступні по 60.
        for (int at = 0, i = 0; at < sub.Length; i++)
        {
            var n = Math.Min(i == 0 ? 56 : 60, sub.Length - at);
            var more = at + n < sub.Length;
            Send(i == 0 ? [.. head, .. sub[at..(at + n)]] : sub[at..(at + n)], (byte)(i << 1 | (more ? 1 : 0)));
            at += n;
        }
        var until = Environment.TickCount64 + 1200;
        while (Receive(until) is { } r)
        {
            if (r.Length >= 3 && r[0] == 0xff && r[1] == bridge) break;
            if (r.Length < 2 || r[0] != bridge) continue;
            if (r[1] == 0 && r.Length >= 4)
            {
                if (r[3] == 0) throw Off();
                continue;
            }
            // 0x10 — повідомлення від навушників, 0x11 — лише підтвердження донгла.
            if (r[1] != 0x10 || r.Length < 7 || r[4] != 0) continue;
            // Коротке ff 00 xx — сповіщення про зміну, а не відмова.
            if (r.Length > 8 && r[5] == 0xff && r[6] == index && r[7] == (func | SwId)) throw new DeviceException($"Навушники відхилили команду, код 0x{r[8]:x2}");
            // Функція й наш номер мають збігтися: G HUB питає те саме паралельно.
            if (r[5] == index && r[6] == (func | SwId)) return r[7..];
        }
        var status = Direct(bridge, 0);
        if (status.Length >= 4 && status[2] == 0 && status[3] == 0) throw Off();
        throw new AsleepException("Навушники не відповіли, спробуй ще раз");
    }

    byte[] Call(ushort id, byte func, params byte[] p)
    {
        if (!features.TryGetValue(id, out var i))
        {
            i = Bridge(0, 0, (byte)(id >> 8), (byte)id)[0];
            features[id] = i;
        }
        return i == 0 ? throw new DeviceException("Навушники цього не підтримують") : Bridge(i, func, p);
    }

    static T? Optional<T>(Func<T> f) where T : class
    {
        try { return f(); }
        catch (AsleepException) { throw; }
        catch (DeviceException) { return null; }
    }

    public (int? Percent, bool Charging) Battery()
    {
        var b = Call(BatteryId, 0);
        return (b.Length > 0 && b[0] <= 100 ? b[0] : null, b.Length > 2 && b[2] is 1 or 2);
    }

    public HeadsetState State()
    {
        var (percent, charging) = Battery();
        var side = Optional(() => Call(SidetoneId, 0));
        var sleep = Optional(() => Call(SleepId, 0));
        var noise = Optional(() => Call(NoiseId, 0));
        var limit = Optional(() => Call(LimiterId, 0));
        return new(percent, charging, side is { Length: >= 4 } && side[3] <= 9 ? side[3] : null, sleep is { Length: > 0 } ? sleep[0] : null,
            noise is { Length: > 0 } ? noise[0] == 1 : null, limit is { Length: > 0 } ? limit[0] == 1 : null);
    }

    public void SetSidetone(int level) => Call(SidetoneId, 0x10, 0, 0xff, (byte)Math.Clamp(level, 0, 9));
    public void SetSleep(int minutes) => Call(SleepId, 0x10, (byte)Math.Clamp(minutes, 0, 90));
    public void SetNoise(bool on) => Call(NoiseId, 0x10, on ? (byte)1 : (byte)0);
    public void SetLimiter(bool on) => Call(LimiterId, 0x10, on ? (byte)1 : (byte)0);
    public void SetEq(EqBand[] bands) => Call(EqId, 0x20, EncodeEq(bands));

    /// <summary>00 00 00, далі десять смуг: частота u16be, Q×32, (дБ×20+120) u16be.</summary>
    public static byte[] EncodeEq(EqBand[] bands)
    {
        if (bands.Length != Bands) throw new DeviceException("Еквалайзер має рівно 10 смуг");
        var o = new List<byte> { 0, 0, 0 };
        foreach (var b in bands)
        {
            if (!double.IsFinite(b.Gain) || !double.IsFinite(b.Q)) throw new DeviceException("Хибне значення еквалайзера");
            var f = Math.Clamp(b.Freq, 20, 20000);
            var g = Math.Clamp((int)Math.Round(b.Gain * 20) + 120, 0, 240);
            o.AddRange([(byte)(f >> 8), (byte)f, (byte)Math.Clamp((int)Math.Round(b.Q * 32), 1, 255), (byte)(g >> 8), (byte)g]);
        }
        return [.. o];
    }
}
