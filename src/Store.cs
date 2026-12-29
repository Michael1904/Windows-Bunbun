using System.IO;

namespace PeriphCtl;

/// <summary>Файли програми: %APPDATA%\periphctl.</summary>
public static class Store
{
    public static readonly string Dir = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), "periphctl");

    /// <summary>Наявну копію не перезаписує; не вдалося зберегти — запису в пристрій не буде.</summary>
    public static void BackupOnce(string name, Func<byte[]> data)
    {
        var path = Path.Combine(Dir, name);
        if (File.Exists(path)) return;
        var bytes = data();
        Directory.CreateDirectory(Dir);
        File.WriteAllBytes(path + ".tmp", bytes);
        File.Move(path + ".tmp", path);
    }

    public static byte[]? ReadBackup(string name) => Path.Combine(Dir, name) is var p && File.Exists(p) ? File.ReadAllBytes(p) : null;

    public static string? ReadText(string name) => Path.Combine(Dir, name) is var p && File.Exists(p) ? File.ReadAllText(p) : null;

    public static void WriteText(string name, string text)
    {
        Directory.CreateDirectory(Dir);
        var p = Path.Combine(Dir, name);
        File.WriteAllText(p + ".tmp", text);
        File.Move(p + ".tmp", p, true);
    }
}
