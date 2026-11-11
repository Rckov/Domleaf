using System.Reflection;

namespace Lavret;

/// <summary>
/// Reads the resources embedded in an assembly under their paths as manifest names.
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