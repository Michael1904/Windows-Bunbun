using System.ComponentModel;
using System.IO;
using System.Runtime.InteropServices;
using Microsoft.Win32.SafeHandles;

namespace PeriphCtl;

/// <summary>Один HID-інтерфейс (колекція) у Windows.</summary>
public sealed record HidInfo(string Path, ushort Vid, ushort Pid, ushort UsagePage, ushort Usage, int InputLen, int OutputLen, int FeatureLen);

public class DeviceException(string message) : Exception(message);

/// <summary>Пристрій не відповідає: спить, вимкнений або поза зоною.</summary>
public sealed class AsleepException(string message) : DeviceException(message);

public sealed class HidPort : IDisposable
{
    readonly SafeFileHandle handle;
    readonly FileStream stream;
    Task<int>? pending;
    byte[] pendingBuf = [];
    public HidInfo Info { get; }

    HidPort(HidInfo info, SafeFileHandle h)
    {
        Info = info;
        handle = h;
        stream = new FileStream(h, FileAccess.ReadWrite, 0, true);
        // Щоб накопичені події не витіснили відповідь.
        HidD_SetNumInputBuffers(h, 512);
    }

    public static HidPort Open(HidInfo info)
    {
        var h = CreateFile(info.Path, 0xC0000000, 3, 0, 3, 0x40000000, 0);
        if (h.IsInvalid) throw new DeviceException($"немає доступу до пристрою: {new Win32Exception(Marshal.GetLastWin32Error()).Message}");
        return new HidPort(info, h);
    }

    /// <summary>Чекає один вхідний звіт; null — нічого не прийшло. Незавершене читання переживає виклик.</summary>
    public byte[]? Read(int timeoutMs)
    {
        if (pending == null)
        {
            pendingBuf = new byte[Math.Max(Info.InputLen, 1)];
            pending = stream.ReadAsync(pendingBuf, 0, pendingBuf.Length);
        }
        try
        {
            if (!pending.Wait(Math.Max(0, timeoutMs))) return null;
            var got = pendingBuf[..pending.Result];
            pending = null;
            return got;
        }
        catch (AggregateException e)
        {
            pending = null;
            throw new DeviceException($"пристрій від'єднався: {e.InnerException?.Message}");
        }
    }

    public void Drain()
    {
        while (Read(0) != null) { }
    }

    public void Write(ReadOnlySpan<byte> data)
    {
        // Windows приймає лише звіт повної довжини.
        var buf = new byte[Math.Max(Info.OutputLen, data.Length)];
        data.CopyTo(buf);
        try
        {
            if (!stream.WriteAsync(buf, 0, buf.Length).Wait(1500)) throw new AsleepException("пристрій не приймає команду");
        }
        catch (AggregateException e)
        {
            throw new DeviceException($"пристрій не приймає команду: {e.InnerException?.Message}");
        }
    }

    public void SetFeature(byte[] data)
    {
        if (!HidD_SetFeature(handle, data, data.Length)) throw new DeviceException($"команду не прийнято: {new Win32Exception(Marshal.GetLastWin32Error()).Message}");
    }

    public byte[] GetFeature(byte id, int len)
    {
        var buf = new byte[len];
        buf[0] = id;
        if (!HidD_GetFeature(handle, buf, len)) throw new DeviceException($"немає відповіді: {new Win32Exception(Marshal.GetLastWin32Error()).Message}");
        return buf;
    }

    public void Dispose()
    {
        CancelIoEx(handle, 0);
        try { pending?.Wait(200); } catch { /* скасоване читання */ }
        stream.Dispose();
        handle.Dispose();
    }

    public static List<HidInfo> List(params ushort[] vendors)
    {
        var found = new List<HidInfo>();
        HidD_GetHidGuid(out var guid);
        var set = SetupDiGetClassDevs(ref guid, 0, 0, 0x12);
        if (set == -1) return found;
        try
        {
            var data = new InterfaceData { Size = Marshal.SizeOf<InterfaceData>() };
            for (uint i = 0; SetupDiEnumDeviceInterfaces(set, 0, ref guid, i, ref data); i++)
            {
                SetupDiGetDeviceInterfaceDetail(set, ref data, 0, 0, out var need, 0);
                var mem = Marshal.AllocHGlobal(need);
                try
                {
                    Marshal.WriteInt32(mem, 8);
                    if (!SetupDiGetDeviceInterfaceDetail(set, ref data, mem, need, out _, 0)) continue;
                    var path = Marshal.PtrToStringUni(mem + 4)!;
                    // Швидкий відсів за шляхом, щоб не відкривати чужі пристрої.
                    if (vendors.Length > 0 && !vendors.Any(v => path.Contains($"vid_{v:x4}", StringComparison.OrdinalIgnoreCase) || path.Contains($"vid&02{v:x4}", StringComparison.OrdinalIgnoreCase))) continue;
                    if (Describe(path) is { } info) found.Add(info);
                }
                finally { Marshal.FreeHGlobal(mem); }
            }
        }
        finally { SetupDiDestroyDeviceInfoList(set); }
        return found;
    }

    static HidInfo? Describe(string path)
    {
        // Без прав читання-запису: клавіатури й мишки Windows тримає монопольно.
        using var h = CreateFile(path, 0, 3, 0, 3, 0, 0);
        if (h.IsInvalid) return null;
        var a = new Attributes { Size = Marshal.SizeOf<Attributes>() };
        if (!HidD_GetAttributes(h, ref a) || !HidD_GetPreparsedData(h, out var pre)) return null;
        try
        {
            return HidP_GetCaps(pre, out var c) == 0x110000 ? new HidInfo(path, a.Vid, a.Pid, c.UsagePage, c.Usage, c.InputLen, c.OutputLen, c.FeatureLen) : null;
        }
        finally { HidD_FreePreparsedData(pre); }
    }

    [StructLayout(LayoutKind.Sequential)] struct InterfaceData { public int Size; public Guid Class; public int Flags; public nint Reserved; }
    [StructLayout(LayoutKind.Sequential)] struct Attributes { public int Size; public ushort Vid, Pid, Version; }
    [StructLayout(LayoutKind.Sequential)]
    struct Caps
    {
        public ushort Usage, UsagePage, InputLen, OutputLen, FeatureLen;
        [MarshalAs(UnmanagedType.ByValArray, SizeConst = 27)] public ushort[] Rest;
    }

    [DllImport("hid.dll")] static extern void HidD_GetHidGuid(out Guid g);
    [DllImport("hid.dll", SetLastError = true)] static extern bool HidD_GetAttributes(SafeFileHandle h, ref Attributes a);
    [DllImport("hid.dll", SetLastError = true)] static extern bool HidD_GetPreparsedData(SafeFileHandle h, out nint p);
    [DllImport("hid.dll")] static extern bool HidD_FreePreparsedData(nint p);
    [DllImport("hid.dll")] static extern int HidP_GetCaps(nint p, out Caps c);
    [DllImport("hid.dll", SetLastError = true)] static extern bool HidD_SetFeature(SafeFileHandle h, byte[] b, int n);
    [DllImport("hid.dll", SetLastError = true)] static extern bool HidD_GetFeature(SafeFileHandle h, byte[] b, int n);
    [DllImport("hid.dll")] static extern bool HidD_SetNumInputBuffers(SafeFileHandle h, int n);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)] static extern SafeFileHandle CreateFile(string p, uint access, uint share, nint sec, uint mode, uint flags, nint t);
    [DllImport("kernel32.dll")] static extern bool CancelIoEx(SafeFileHandle h, nint o);
    [DllImport("setupapi.dll", CharSet = CharSet.Unicode)] static extern nint SetupDiGetClassDevs(ref Guid g, nint e, nint w, int f);
    [DllImport("setupapi.dll")] static extern bool SetupDiEnumDeviceInterfaces(nint s, nint d, ref Guid g, uint i, ref InterfaceData o);
    [DllImport("setupapi.dll", CharSet = CharSet.Unicode, EntryPoint = "SetupDiGetDeviceInterfaceDetailW")] static extern bool SetupDiGetDeviceInterfaceDetail(nint s, ref InterfaceData d, nint o, int n, out int need, nint x);
    [DllImport("setupapi.dll")] static extern bool SetupDiDestroyDeviceInfoList(nint s);
}
