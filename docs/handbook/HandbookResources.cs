namespace Domleaf.Handbook;

internal static class HandbookResources
{
    internal static string Source(string path)
    {
        using Stream stream = typeof(HandbookResources).Assembly.GetManifestResourceStream(path)
            ?? throw new FileNotFoundException("The Handbook resource was not found.", path);
        using StreamReader reader = new(stream);
        return reader.ReadToEnd();
    }
}