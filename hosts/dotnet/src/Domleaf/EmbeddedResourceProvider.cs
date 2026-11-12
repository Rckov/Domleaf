using System.Reflection;

namespace Domleaf;

/// <summary>
/// Reads the resources of an assembly whose manifest names are their paths, such as <c>Views/Main.html</c>.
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