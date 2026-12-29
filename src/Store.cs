using System.IO;

namespace Bunbun;

/// <summary>Файли програми: %APPDATA%\Bunbun.</summary>
public static class Store
{
    public static readonly string Dir = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), "Bunbun");

    /// <summary>До перейменування файли лежали в теці periphctl. Копіюємо, стару теку не чіпаємо.</summary>
    static Store()
    {
        var old = Path.Combine(Path.GetDirectoryName(Dir)!, "periphctl");
        if (Directory.Exists(Dir) || !Directory.Exists(old)) return;
        // Спершу поруч, щоб перерваний перенос не лишив половини копій.
        var part = Dir + ".tmp";
        Directory.CreateDirectory(part);
        foreach (var f in new[] { "config.json", "f75-backup.bin", "g305-sectors.bin" })
            if (File.Exists(Path.Combine(old, f))) File.Copy(Path.Combine(old, f), Path.Combine(part, f), true);
        Directory.Move(part, Dir);
    }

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
