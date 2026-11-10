using System.Collections.Concurrent;
using System.Reflection;
using Lavret.Resources;

namespace Taskmgr.Services;

internal sealed class TaskmgrResources(Assembly assembly) : IResourceProvider
{
    private readonly EmbeddedResourceProvider _embedded = new(assembly);
    private readonly ConcurrentDictionary<string, Resource> _generated = new(StringComparer.Ordinal);
    private int _nextId;

    public string? ReadText(string name) => _embedded.ReadText(name);

    public bool TryGet(string uri, out Resource? resource) =>
        _generated.TryGetValue(uri, out resource) || _embedded.TryGet(uri, out resource);

    public string AddPng(byte[] content)
    {
        string uri = $"memory:/icons/{Interlocked.Increment(ref _nextId)}.png";
        _generated[uri] = new Resource(uri, "image/png", ResourceKind.RasterImage, content);
        return uri;
    }
}