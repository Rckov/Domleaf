using System.Globalization;
using System.Text;
using Lavret;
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
    private const double MinimumBar = 1.5;
    private const double BarWidth = 0.7;

    public void Register(Application application)
    {
        application.AddConverter("icon", value => icons.Find((string?)value));
        application.AddConverter("count", value => format.Count(Long(value)));
        application.AddConverter("percent", value => format.Percent(Double(value)));
        application.AddConverter("size", value => format.Size(Long(value)));
        application.AddConverter("rate", value => format.Rate(Double(value)));
        application.AddConverter("networkRate", value => format.NetworkRate(Double(value)));
        application.AddConverter("frequency", value => format.Frequency(Double(value)));
        application.AddConverter("duration", value => format.Duration((TimeSpan?)value));
        application.AddConverter("uptime", value => value is TimeSpan time ? format.Uptime(time) : string.Empty);
        application.AddConverter("text", value => format.Text((string?)value));
        application.AddConverter("fill", value => Double(value) ?? 0);
        application.AddConverter("rest", value => 100 - (Double(value) ?? 0));
        application.AddConverter("plot", value => Plot((IReadOnlyList<double?>)value!));
        application.AddConverter("pid", value => value is int pid && pid > 0 ? format.Count(pid) : string.Empty);
        application.AddConverter("initial", value => value is string { Length: > 0 } name ? name[..1].ToUpperInvariant() : string.Empty);
        application.AddConverter("avatar", value => value is string { Length: > 0 } name ? (name[0] + name.Length) % AvatarColors : 0);
        application.AddConverter("scope", new LocalizedConverter(strings, "Scope").Convert);
        application.AddConverter("session", new LocalizedConverter(strings, "Session").Convert);
        application.AddConverter("service", new LocalizedConverter(strings, "State").Convert);
        application.AddConverter("sessionTone", value => value is SessionState.Active ? "running" : "idle");
        application.AddConverter("serviceTone", value => value switch
        {
            ServiceState.Running => "running",
            ServiceState.Stopped or ServiceState.Paused or null => "idle",
            _ => "pending",
        });
        application.AddConverter("cpuHeat", new HeatConverter(0.5, 2, 5, 15, 40).Convert);
        application.AddConverter("memoryHeat", new HeatConverter(50e6, 150e6, 400e6, 1e9, 2e9).Convert);
        application.AddConverter("diskHeat", new HeatConverter(100e3, 500e3, 2e6, 8e6, 25e6).Convert);
    }

    private static string Plot(IReadOnlyList<double?> series)
    {
        StringBuilder path = new();
        for (int index = 0; index < series.Count; index++)
        {
            double top = 100 - Math.Clamp(series[index] ?? 0, MinimumBar, 100);
            path.Append(CultureInfo.InvariantCulture, $"M{index} 100V{top:0.##}h{BarWidth}V100Z");
        }

        return path.ToString();
    }

    private long? Long(object? value) => value is null ? null : System.Convert.ToInt64(value, CultureInfo.InvariantCulture);

    private double? Double(object? value) => value is null ? null : System.Convert.ToDouble(value, CultureInfo.InvariantCulture);
}