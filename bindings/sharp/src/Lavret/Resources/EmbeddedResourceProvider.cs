using System.Reflection;

namespace Lavret.Resources;

/// <summary>
/// Reads resources embedded in an assembly whose manifest name equals the path, such as
/// <c>Views/Theme.css</c>.
/// </summary>
public sealed class EmbeddedResourceProvider(Assembly assembly) : IResourceProvider
{
    public bool TryLoad(string path, out ReadOnlyMemory<byte> content)
    {
        using Stream? stream = assembly.GetManifestResourceStream(path);
        if (stream is null)
        {
            content = default;
            return false;
        }

        byte[] bytes = new byte[stream.Length];
        stream.ReadExactly(bytes);
        content = bytes;
        return true;
    }
}