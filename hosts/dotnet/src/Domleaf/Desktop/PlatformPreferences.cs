namespace Domleaf.Desktop;

public enum PlatformTheme : uint { Unspecified, Light, Dark }
public sealed record PlatformPreferencesSnapshot(PlatformTheme Theme, bool? ReducedMotion);

/// <summary>System appearance on the application thread. Unknown settings remain unspecified.
/// Changed reports actual changes while the application is running.</summary>
public interface IPlatformPreferences
{
    PlatformPreferencesSnapshot Current { get; }
    event EventHandler<PlatformPreferencesSnapshot>? Changed;
}
internal sealed class PlatformPreferences(Application app) : IPlatformPreferences
{
    private EventHandler<PlatformPreferencesSnapshot>? _changed;
    public PlatformPreferencesSnapshot Current => app.GetActiveCore().CurrentPreferences();
    public event EventHandler<PlatformPreferencesSnapshot>? Changed
    {
        add
        {
            app.GetActiveCore();
            if (_changed == null && value != null) app.WatchPreferences(true);
            _changed += value;
        }
        remove
        {
            app.GetActiveCore();
            _changed -= value;
            if (_changed == null) app.WatchPreferences(false);
        }
    }
    internal void Notify(PlatformPreferencesSnapshot value) => _changed?.Invoke(this, value);
    internal void Stop() => _changed = null;
}
