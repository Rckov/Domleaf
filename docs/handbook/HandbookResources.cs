namespace Domleaf.Handbook;

internal static class HandbookResources
{
    internal static string Source(string path)
    {
        using var stream = typeof(HandbookResources).Assembly.GetManifestResourceStream(path)
            ?? throw new FileNotFoundException("Отсутствует встроенный ресурс справочника.", path);
        using var reader = new StreamReader(stream);
        return reader.ReadToEnd();
    }
}
