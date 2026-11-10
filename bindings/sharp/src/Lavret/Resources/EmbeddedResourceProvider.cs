using System.Reflection;
using System.Text;

namespace Lavret.Resources;

public sealed class EmbeddedResourceProvider(Assembly assembly) : IResourceProvider
{
    private readonly string[] _names = assembly.GetManifestResourceNames();

    public string? ReadText(string name)
    {
        string? resourceName = Find(name);
        if (resourceName is null)
        {
            return null;
        }

        using Stream stream = assembly.GetManifestResourceStream(resourceName)!;
        using StreamReader reader = new(stream, Encoding.UTF8, true);
        return reader.ReadToEnd();
    }

    public bool TryGet(string uri, out Resource? resource)
    {
        resource = null;
        if (!Uri.TryCreate(uri, UriKind.Absolute, out Uri? address) || address.Scheme != "memory")
        {
            return false;
        }

        string path = Uri.UnescapeDataString(address.AbsolutePath).TrimStart('/');
        string? resourceName = Find(path);
        if (resourceName is null || !TryDescribe(path, out ResourceKind kind, out string mediaType))
        {
            return false;
        }

        using Stream stream = assembly.GetManifestResourceStream(resourceName)!;
        byte[] content = new byte[stream.Length];
        stream.ReadExactly(content);
        resource = new Resource(uri, mediaType, kind, content);
        return true;
    }

    private string? Find(string name)
    {
        string suffix = name.Replace('\\', '.').Replace('/', '.');
        for (int index = 0; index < _names.Length; index++)
        {
            if (_names[index].EndsWith(suffix, StringComparison.Ordinal))
            {
                return _names[index];
            }
        }

        return null;
    }

    private bool TryDescribe(string path, out ResourceKind kind, out string mediaType)
    {
        string extension = Path.GetExtension(path).ToLowerInvariant();
        (ResourceKind ResourceKind, string? MediaType) description = extension switch
        {
            ".css" => (ResourceKind.AuthorStyleSheet, "text/css"),
            ".svg" => (ResourceKind.SvgDocument, "image/svg+xml"),
            ".png" => (ResourceKind.RasterImage, "image/png"),
            ".jpg" or ".jpeg" => (ResourceKind.RasterImage, "image/jpeg"),
            ".gif" => (ResourceKind.RasterImage, "image/gif"),
            ".webp" => (ResourceKind.RasterImage, "image/webp"),
            ".woff" => (ResourceKind.Font, "font/woff"),
            ".woff2" => (ResourceKind.Font, "font/woff2"),
            ".ttf" => (ResourceKind.Font, "font/ttf"),
            ".otf" => (ResourceKind.Font, "font/otf"),
            _ => default,
        };
        kind = description.ResourceKind;
        mediaType = description.MediaType ?? string.Empty;
        return description.MediaType is not null;
    }
}