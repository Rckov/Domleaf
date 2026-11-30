using System.Reflection;

namespace Domleaf.Resources;

/// <summary>
/// Reads the resources of an assembly whose manifest names are their paths, such as <c>Views/Main.html</c>.
/// </summary>
/// <param name="assembly">Assembly that contains the embedded resources.</param>
public sealed class EmbeddedResourceProvider(Assembly assembly) : IResourceProvider
{
    /// <summary>
    /// Looks up the bytes of a provider-relative resource.
    /// </summary>
    /// <param name="path">Provider-relative resource path.</param>
    /// <param name="content">Receives the resource bytes, including an empty sequence for an empty resource.</param>
    /// <returns>True if the resource exists, including when its length is zero.</returns>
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
