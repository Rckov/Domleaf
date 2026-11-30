using System.Runtime.InteropServices;
using Microsoft.Win32;
using Domleaf;
using Domleaf.Desktop;
using Domleaf.Windowing;

[System.Runtime.Versioning.SupportedOSPlatform("windows")]
internal static partial class PreferenceProbe
{
    [LibraryImport("advapi32.dll")]
    private static partial int RegOverridePredefKey(nint key, nint replacement);
    [LibraryImport("user32.dll", EntryPoint = "FindWindowW", StringMarshalling = StringMarshalling.Utf16)]
    private static partial nint FindWindow(string className, string? title);
    [LibraryImport("user32.dll")]
    private static partial uint GetWindowThreadProcessId(nint window, out uint process);
    [LibraryImport("user32.dll", EntryPoint = "SendMessageTimeoutW")]
    private static partial nint SendMessageTimeout(nint window, uint message, nuint key, nint value, uint flags, uint timeout, out nuint result);
    internal static int Run()
    {
        using var app = new Application(new Assets());
        var actual = app.Preferences.Current;
        Console.WriteLine($"Windows preferences theme={actual.Theme}, reducedMotion={actual.ReducedMotion}");
        using var user = RegistryKey.OpenBaseKey(RegistryHive.CurrentUser, RegistryView.Default);
        string branch = $@"Software\DomleafPreferenceProbe-{Guid.NewGuid():N}";
        using var isolated = user.CreateSubKey(branch);
        const string personal = @"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
        const string setting = "AppsUseLightTheme";
        var window = app.OpenWindow(new WindowOptions { Page = "probe.html" });
        Exception? failure = null;
        int events = 0;
        try
        {
            app.Dispatcher.Post(async () =>
            {
                bool redirected = false;
                try
                {
                    await window.WaitForOpenAsync();
                    var caps = await app.GetCapabilitiesAsync();
                    if (caps.IsAvailable(PlatformCapability.Theme) != (actual.Theme != PlatformTheme.Unspecified) ||
                        caps.IsAvailable(PlatformCapability.ReducedMotion) != actual.ReducedMotion.HasValue)
                        throw new InvalidDataException("Preference capabilities");
                    if (RegOverridePredefKey(unchecked((nint)(int)0x80000001), isolated.Handle.DangerousGetHandle()) != 0)
                        throw new InvalidOperationException("Process-local registry override failed.");
                    redirected = true;
                    using var settings = isolated.CreateSubKey(personal);
                    if ((await app.GetCapabilitiesAsync()).IsAvailable(PlatformCapability.Theme) || app.Preferences.Current.Theme != PlatformTheme.Unspecified) throw new InvalidDataException("Unknown theme");
                    settings.SetValue(setting, 1, RegistryValueKind.DWord);
                    var changed = new TaskCompletionSource(TaskCreationOptions.RunContinuationsAsynchronously);
                    int thread = Environment.CurrentManagedThreadId;
                    void Changed(object? sender, PlatformPreferencesSnapshot snapshot)
                    {
                        if (snapshot.Theme != PlatformTheme.Dark || Environment.CurrentManagedThreadId != thread)
                            throw new InvalidDataException("Preference change value or thread");
                        ++events;
                        changed.TrySetResult();
                    }
                    app.Preferences.Changed += Changed;
                    var watcher = FindWindow("Domleaf.Settings.v8", null);
                    if (watcher == 0 || GetWindowThreadProcessId(watcher, out var pid) == 0 || pid != Environment.ProcessId)
                        throw new InvalidOperationException("Missing test process preferences listener");
                    settings.SetValue(setting, 0, RegistryValueKind.DWord);
                    if (SendMessageTimeout(watcher, 0x1a, 0, 0, 2, 1000, out _) == 0) throw new InvalidOperationException("Cannot notify preference listener");
                    await changed.Task.WaitAsync(TimeSpan.FromSeconds(3));
                    if (SendMessageTimeout(watcher, 0x1a, 0, 0, 2, 1000, out _) == 0) throw new InvalidOperationException("Cannot repeat setting notification");
                    await Task.Delay(150);
                    app.Preferences.Changed -= Changed;
                    if (events != 1 || FindWindow("Domleaf.Settings.v8", null) == watcher)
                        throw new InvalidDataException("Duplicate change or subscription still active");
                }
                catch (Exception error) { failure = error; }
                finally
                {
                    if (redirected && RegOverridePredefKey(unchecked((nint)(int)0x80000001), 0) != 0)
                        failure = new InvalidOperationException("Could not remove process-local registry override");
                    app.Quit();
                }
            });
            app.Run();
            if (failure != null) throw new InvalidDataException("Preference integration", failure);
            if (events != 1) throw new InvalidDataException("Preference event missing");
            Console.WriteLine("PASS actual preferences, process-local unknown/change, UI delivery and unsubscribe");
            return 0;
        }
        finally { user.DeleteSubKeyTree(branch, false); }
    }
}
