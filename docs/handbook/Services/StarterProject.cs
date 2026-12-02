using System.IO.Compression;
using System.Reflection;
using Domleaf.Storage;

namespace Domleaf.Handbook.Services;

internal static class StarterProject
{
    internal static async Task SaveAsync(IStorageFile destination, string sdk)
    {
        if (destination.TryGetLocalPath(out string? path))
        {
            await Task.Run(() => SaveLocal(path, sdk));
            return;
        }

        using MemoryStream buffer = new();
        await Task.Run(() => Write(buffer, sdk));
        buffer.Position = 0;
        using Stream output = await destination.OpenWriteAsync(StorageWriteMode.Replace);
        await buffer.CopyToAsync(output);
    }

    private static void SaveLocal(string path, string sdk)
    {
        string temporary = Path.Combine(Path.GetDirectoryName(path)!, Path.GetRandomFileName());
        FileStream output = new(temporary, FileMode.CreateNew, FileAccess.Write, FileShare.None);
        try
        {
            using (output)
            {
                Write(output, sdk);
            }
            File.Move(temporary, path, overwrite: true);
        }
        finally
        {
            File.Delete(temporary);
        }
    }

    private static void Write(Stream output, string sdk)
    {
        string projectPrefix = $"Starter/{sdk}/";
        const string sharedPrefix = "Starter/shared/";
        Assembly assembly = typeof(StarterProject).Assembly;
        using ZipArchive archive = new(output, ZipArchiveMode.Create, leaveOpen: true);

        foreach (string name in assembly.GetManifestResourceNames())
        {
            string prefix = name.StartsWith(sharedPrefix, StringComparison.Ordinal) ? sharedPrefix : projectPrefix;
            if (name.StartsWith(prefix, StringComparison.Ordinal))
            {
                using Stream source = assembly.GetManifestResourceStream(name)!;
                using Stream entry = archive.CreateEntry(name[prefix.Length..]).Open();
                source.CopyTo(entry);
            }
        }

        bool csharp = sdk == "cs";
        archive.CreateEntryFromFile(Path.Combine(AppContext.BaseDirectory, "Domleaf.dll"),
            csharp ? "sdk/Domleaf.dll" : "sdk/bin/Domleaf.dll");
        if (!csharp)
        {
            using StreamWriter metadata = new(archive.CreateEntry("sdk/domleaf-native.json").Open());
            var version = typeof(Application).Assembly.GetName().Version!;
            metadata.Write($$"""{"version":"{{version.ToString(3)}}"}""");
        }
    }
}