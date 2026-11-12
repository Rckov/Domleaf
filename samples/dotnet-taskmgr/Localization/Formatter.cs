using Taskmgr.Abstractions;
using Taskmgr.Models;

namespace Taskmgr.Localization;

internal class Formatter(ILocalizer strings, AppSettings settings) : IFormatter
{
    private const string Missing = "—";
    private const double Kilo = 1024;
    private const double Mega = Kilo * Kilo;
    private const double Giga = Mega * Kilo;
    private const double Tera = Giga * Kilo;

    public bool BitRates { get; set; } = settings.BitRates;

    public string Text(string? value) => value ?? Missing;

    public string Count(long? value) => value is { } number ? number.ToString("N0", strings.Culture) : Missing;

    public string Percent(double? value) => value is { } percent ? Number(percent, percent < 10 ? 1 : 0) + "%" : Missing;

    public string Size(long? bytes) => bytes switch
    {
        null => Missing,
        >= (long)Tera => Number(bytes.Value / Tera, 1) + " " + strings.Get("UnitTB"),
        >= (long)Giga => Number(bytes.Value / Giga, 1) + " " + strings.Get("UnitGB"),
        >= (long)Mega => Number(bytes.Value / Mega, 0) + " " + strings.Get("UnitMB"),
        _ => Number(bytes.Value / Kilo, 0) + " " + strings.Get("UnitKB"),
    };

    public string Rate(double? bytesPerSecond) => bytesPerSecond switch
    {
        null => Missing,
        < Mega => Number(bytesPerSecond.Value / Kilo, 1) + " " + strings.Get("UnitKBs"),
        _ => Number(bytesPerSecond.Value / Mega, 1) + " " + strings.Get("UnitMBs"),
    };

    public string NetworkRate(double? bytesPerSecond)
    {
        if (!BitRates || bytesPerSecond is not { } bytes)
        {
            return Rate(bytesPerSecond);
        }

        double bits = bytes * 8;
        return bits switch
        {
            >= 1e9 => Number(bits / 1e9, 1) + " " + strings.Get("UnitGbps"),
            >= 1e6 => Number(bits / 1e6, 1) + " " + strings.Get("UnitMbps"),
            _ => Number(bits / 1e3, 0) + " " + strings.Get("UnitKbps"),
        };
    }

    public string Frequency(double? megahertz) =>
        megahertz is { } value ? Number(value / 1000, 2) + " " + strings.Get("UnitGHz") : Missing;

    public string Duration(TimeSpan? time) =>
        time is { } span ? $"{(int)span.TotalHours}:{span.Minutes:00}:{span.Seconds:00}" : Missing;

    public string Uptime(TimeSpan time)
    {
        string clock = $"{time.Hours}{strings.Get("UnitHour")} {time.Minutes}{strings.Get("UnitMinute")}";
        return time.TotalDays >= 1 ? $"{(int)time.TotalDays}{strings.Get("UnitDay")} {clock}" : clock;
    }

    private string Number(double value, int decimals) => value.ToString("F" + decimals, strings.Culture);
}