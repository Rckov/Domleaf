namespace Domleaf.Desktop;

/// <summary>
/// Color scheme reported by the platform.
/// </summary>
public enum PlatformTheme : uint
{
    /// <summary>
    /// The platform supplied no known theme.
    /// </summary>
    Unspecified,

    /// <summary>
    /// The platform prefers a light color scheme.
    /// </summary>
    Light,

    /// <summary>
    /// The platform prefers a dark color scheme.
    /// </summary>
    Dark
}

/// <summary>
/// Platform preferences observed together.
/// </summary>
/// <param name="Theme">Color scheme reported by the platform.</param>
/// <param name="ReducedMotion">True if reduced motion is requested, false if disabled, or null if unknown.</param>
public sealed record PlatformPreferencesSnapshot(PlatformTheme Theme, bool? ReducedMotion);

/// <summary>
/// System appearance on the application thread. Unknown settings remain unspecified.
/// Changed reports actual changes while the application is running.
/// </summary>
public interface IPlatformPreferences
{
    /// <summary>
    /// Most recently observed platform preferences.
    /// </summary>
    PlatformPreferencesSnapshot Current
    {
        get;
    }

    /// <summary>
    /// Raised on the application thread when a preference changes.
    /// </summary>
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
            if (_changed == null && value != null)
            {
                app.WatchPreferences(true);
            }

            _changed += value;
        }
        remove
        {
            app.GetActiveCore();
            _changed -= value;
            if (_changed == null)
            {
                app.WatchPreferences(false);
            }
        }
    }
    internal void Notify(PlatformPreferencesSnapshot value)
    {
        _changed?.Invoke(this, value);
    }

    internal void Stop()
    {
        _changed = null;
    }
}