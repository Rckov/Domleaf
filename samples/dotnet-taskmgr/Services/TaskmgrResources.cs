using System.Collections.Concurrent;
using System.Reflection;
using Domleaf;

namespace Taskmgr.Services;

internal sealed class TaskmgrResources(Assembly assembly) : IResourceProvider
{
    private const string Scheme = "memory:/";

    private readonly EmbeddedResourceProvider _embedded = new(assembly);
    private readonly ConcurrentDictionary<string, byte[]> _generated = new(StringComparer.Ordinal);
    private int _nextId;

    public bool TryLoad(string path, out ReadOnlyMemory<byte> content)
    {
        if (_generated.TryGetValue(path, out byte[]? generated))
        {
            content = generated;
            return true;
        }

        return _embedded.TryLoad(path, out content);
    }

    public string AddPng(byte[] content)
    {
        string path = $"icons/{Interlocked.Increment(ref _nextId)}.png";
        _generated[path] = content;
        return Scheme + path;
    }

    public void RemovePng(string uri) => _generated.TryRemove(uri[Scheme.Length..], out _);
}