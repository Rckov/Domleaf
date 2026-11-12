using Taskmgr.Services.Native;

namespace Taskmgr.Services;

internal unsafe class PerformanceCounters : IDisposable
{
    private const uint MoreData = 0x800007D2;
    private const uint NoData = 0x800007D5;

    // Two collections too close in time leave the interval without a value.
    private const uint NegativeDenominator = 0x800007D6;
    private const uint FormatDouble = 0x00000200;
    private readonly Dictionary<string, nint> _counters = new(StringComparer.Ordinal);
    private readonly nint _query;

    public PerformanceCounters()
    {
        Check(NativeMethods.PdhOpenQuery(null, 0, out _query));
    }

    public void Add(string name, string path)
    {
        uint status = NativeMethods.PdhAddEnglishCounter(
            _query,
            path,
            0,
            out nint counter);
        if (status == 0)
        {
            _counters.Add(name, counter);
        }
    }

    public void Collect()
    {
        uint status = NativeMethods.PdhCollectQueryData(_query);
        if (status != NoData)
        {
            Check(status);
        }
    }

    public Dictionary<string, double> Read(string name)
    {
        Dictionary<string, double> values = new(StringComparer.Ordinal);
        if (!_counters.TryGetValue(name, out nint counter))
        {
            return values;
        }
        uint bytes = 0;
        uint count = 0;
        uint status = NativeMethods.PdhGetFormattedCounterArray(
            counter,
            FormatDouble,
            ref bytes,
            ref count,
            null);
        if (status is NoData or NegativeDenominator)
        {
            return values;
        }

        if (status != MoreData)
        {
            Check(status);
        }

        byte[] buffer = new byte[bytes];
        fixed (byte* pointer = buffer)
        {
            status = NativeMethods.PdhGetFormattedCounterArray(
                counter,
                FormatDouble,
                ref bytes,
                ref count,
                pointer);
            if (status is NoData or NegativeDenominator)
            {
                return values;
            }

            Check(status);
            CounterItem* items = (CounterItem*)pointer;
            for (int index = 0; index < count; index++)
            {
                CounterItem item = items[index];
                if (item.Value.Status <= 1)
                {
                    values[new string((char*)item.Name)] = item.Value.Number;
                }
            }
        }

        return values;
    }

    public void Dispose() => NativeMethods.PdhCloseQuery(_query);

    private void Check(uint status)
    {
        if (status != 0)
        {
            throw new InvalidOperationException(
                $"Performance counters failed with status 0x{status:X8}.");
        }
    }
}