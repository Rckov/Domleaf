using Lavret.Binding;
using Taskmgr.Abstractions;
using Taskmgr.Models;

namespace Taskmgr.Services;

internal class SnapshotLoop(ISystemSampler sampler, Func<IUiDispatcher?> dispatcher, AppSettings settings) : ISnapshotLoop
{
    private readonly Lock _gate = new();
    private Timer? _timer;
    private int _reading;
    private bool _disposed;

    public event Action<Snapshot>? Updated;

    public int Interval
    {
        get;
        set
        {
            field = value;
            _timer?.Change(value, value);
        }
    } = settings.Interval;

    public void Start() => _timer = new Timer(_ => Read(), null, 0, Interval);

    public void Dispose()
    {
        _timer?.Dispose();
        lock (_gate)
        {
            _disposed = true;
        }
    }

    private void Read()
    {
        IUiDispatcher? target = dispatcher();
        if (target is null || Interlocked.CompareExchange(ref _reading, 1, 0) != 0)
        {
            return;
        }

        Snapshot? snapshot;
        lock (_gate)
        {
            snapshot = _disposed ? null : sampler.Read();
        }

        if (snapshot is null)
        {
            Volatile.Write(ref _reading, 0);
            return;
        }

        target.Post(() => Publish(snapshot));
    }

    private void Publish(Snapshot snapshot)
    {
        try
        {
            Updated?.Invoke(snapshot);
        }
        finally
        {
            Volatile.Write(ref _reading, 0);
        }
    }
}