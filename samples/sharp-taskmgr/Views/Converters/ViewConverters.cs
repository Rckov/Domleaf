using System.Globalization;
using Lavret.Binding;
using Taskmgr.Abstractions;
using Taskmgr.Models.Services;
using Taskmgr.Models.Sessions;

namespace Taskmgr.Views.Converters;

internal class ViewConverters(
    IFormatter format,
    ILocalizer strings,
    IProcessIcons icons)
{
    private const int AvatarColors = 6;

    public ValueConverters Create() => new ValueConverters()
        .Add("icon", value => icons.Find((string?)value))
        .Add("count", value => format.Count(Long(value)))
        .Add("percent", value => format.Percent(Double(value)))
        .Add("size", value => format.Size(Long(value)))
        .Add("rate", value => format.Rate(Double(value)))
        .Add("networkRate", value => format.NetworkRate(Double(value)))
        .Add("frequency", value => format.Frequency(Double(value)))
        .Add("duration", value => format.Duration((TimeSpan?)value))
        .Add("uptime", value => value is TimeSpan time ? format.Uptime(time) : string.Empty)
        .Add("text", value => format.Text((string?)value))
        .Add("fill", value => Double(value) ?? 0)
        .Add("rest", value => 100 - (Double(value) ?? 0))
        .Add("pid", value => value is int pid && pid > 0 ? format.Count(pid) : string.Empty)
        .Add("initial", value => value is string { Length: > 0 } name ? name[..1].ToUpperInvariant() : string.Empty)
        .Add("avatar", value => value is string { Length: > 0 } name ? (name[0] + name.Length) % AvatarColors : 0)
        .Add("scope", new LocalizedConverter(strings, "Scope").Convert)
        .Add("session", new LocalizedConverter(strings, "Session").Convert)
        .Add("service", new LocalizedConverter(strings, "State").Convert)
        .Add("sessionTone", value => value is SessionState.Active ? "running" : "idle")
        .Add("serviceTone", value => value switch
        {
            ServiceState.Running => "running",
            ServiceState.Stopped or ServiceState.Paused or null => "idle",
            _ => "pending",
        })
        .Add("cpuHeat", new HeatConverter(0.5, 2, 5, 15, 40).Convert)
        .Add("memoryHeat", new HeatConverter(50e6, 150e6, 400e6, 1e9, 2e9).Convert)
        .Add("diskHeat", new HeatConverter(100e3, 500e3, 2e6, 8e6, 25e6).Convert);

    private long? Long(object? value) => value is null ? null : System.Convert.ToInt64(value, CultureInfo.InvariantCulture);

    private double? Double(object? value) => value is null ? null : System.Convert.ToDouble(value, CultureInfo.InvariantCulture);
}