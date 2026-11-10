namespace Taskmgr.Abstractions;

internal interface IFormatter
{
    bool BitRates { get; set; }

    string Text(string? value);

    string Count(long? value);

    string Percent(double? value);

    string Size(long? bytes);

    string Rate(double? bytesPerSecond);

    string NetworkRate(double? bytesPerSecond);

    string Frequency(double? megahertz);

    string Duration(TimeSpan? time);

    string Uptime(TimeSpan time);
}