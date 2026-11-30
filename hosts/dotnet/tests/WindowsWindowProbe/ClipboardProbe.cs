using System.ComponentModel;
using System.Runtime.InteropServices;
using Domleaf;
using Domleaf.Windowing;

internal static partial class ClipboardProbe
{
    [LibraryImport("user32.dll", EntryPoint = "CreateWindowStationW", StringMarshalling = StringMarshalling.Utf16, SetLastError = true)]
    private static partial nint CreateWindowStation(string? name, uint flags, uint access, nint security);
    [LibraryImport("user32.dll", SetLastError = true)] private static partial int SetProcessWindowStation(nint station);
    [LibraryImport("user32.dll")] private static partial nint GetProcessWindowStation();
    [LibraryImport("user32.dll")] private static partial int CloseWindowStation(nint station);
    [LibraryImport("user32.dll", EntryPoint = "CreateDesktopW", StringMarshalling = StringMarshalling.Utf16, SetLastError = true)]
    private static partial nint CreateDesktop(string name, nint device, nint mode, uint flags, uint access, nint security);

    [LibraryImport("user32.dll")] private static partial nint GetThreadDesktop(uint thread);
    [LibraryImport("kernel32.dll")] private static partial uint GetCurrentThreadId();
    [LibraryImport("user32.dll")] private static partial int CloseDesktop(nint desktop);
    [LibraryImport("user32.dll", SetLastError = true)] private static partial int OpenClipboard(nint window);
    [LibraryImport("user32.dll", SetLastError = true)] private static partial int CloseClipboard();

    private static readonly string[] Samples = ["", "Текст Ω — Windows"];
    private static void Check(bool ok, [System.Runtime.CompilerServices.CallerArgumentExpression(nameof(ok))] string? expression = null)
    {
        if (!ok) throw new Win32Exception(Marshal.GetLastPInvokeError(), expression);
    }

    [StructLayout(LayoutKind.Sequential)]
    private unsafe struct Startup
    {
        public uint Size;
        public nint Reserved;
        public char* Desktop;
        public nint Title;
        public uint X, Y, Width, Height, CharsX, CharsY, Fill, Flags;
        public ushort Show, Bytes;
        public nint Data, In, Out, Err;
    }
    [StructLayout(LayoutKind.Sequential)]
    private struct ProcessInfo { public nint Process, Thread; public uint Pid, Tid; }
    [LibraryImport("kernel32.dll", EntryPoint = "CreateProcessW", StringMarshalling = StringMarshalling.Utf16, SetLastError = true)]
    private static unsafe partial int CreateProcess(string app, char* command, nint processSecurity, nint threadSecurity,
        int inherit, uint flags, nint environment, nint directory, ref Startup startup, out ProcessInfo info);
    [LibraryImport("kernel32.dll")] private static partial uint WaitForSingleObject(nint handle, uint timeout);
    [LibraryImport("kernel32.dll", SetLastError = true)] private static partial int GetExitCodeProcess(nint process, out uint code);
    [LibraryImport("kernel32.dll", SetLastError = true)] private static partial int CloseHandle(nint handle);
    [LibraryImport("user32.dll", EntryPoint = "GetUserObjectInformationW", SetLastError = true)]
    private static unsafe partial int UserObjectInformation(nint handle, int index, char* data, uint bytes, out uint needed);
    private static unsafe string ObjectName(nint handle)
    {
        char* name = stackalloc char[256];
        Check(UserObjectInformation(handle, 2, name, 512, out _) != 0);
        return new string(name);
    }

    internal static int Child(string station)
    {
        if (!station.StartsWith("Domleaf-", StringComparison.Ordinal) || !Guid.TryParseExact(station[8..], "N", out _)
            || ObjectName(GetProcessWindowStation()) != station || ObjectName(GetThreadDesktop(GetCurrentThreadId())) != "Probe")
            throw new InvalidOperationException("Clipboard test requires its dedicated station and desktop.");
        return Verify(write: true);
    }

    internal static unsafe int Run(bool cpp = false)
    {
        var previous = GetProcessWindowStation();
        string name = "Domleaf-" + Guid.NewGuid().ToString("N");
        var station = CreateWindowStation(name, 1, 0x02000000, 0);
        Check(station != 0);
        try
        {
            Check(SetProcessWindowStation(station) != 0);
            nint desktop;
            try { desktop = CreateDesktop("Probe", 0, 0, 0, 0x02000000, 0); Check(desktop != 0); }
            finally { Check(SetProcessWindowStation(previous) != 0); }
            try
            {
                string exe = cpp ? Path.Combine(AppContext.BaseDirectory, "CppClipboardProbe.exe") : Environment.ProcessPath!;
                char[] command = ($"\"{exe}\" clipboard-private-child {name}" + '\0').ToCharArray();
                fixed (char* desktopName = name + "\\Probe", commandLine = command)
                {
                    Startup startup = new() { Size = (uint)sizeof(Startup), Desktop = desktopName };
                    Check(CreateProcess(exe, commandLine, 0, 0, 0, 0x08000000, 0, 0, ref startup, out var info) != 0);
                    try
                    {
                        Check(WaitForSingleObject(info.Process, 45000) == 0);
                        Check(GetExitCodeProcess(info.Process, out uint code) != 0);
                        if (code != 0) throw new InvalidOperationException($"Private clipboard worker exit 0x{code:X}.");
                    }
                    finally
                    {
                        try { Check(CloseHandle(info.Thread) != 0); }
                        finally { Check(CloseHandle(info.Process) != 0); }
                    }
                }
            }
            finally { Check(CloseDesktop(desktop) != 0); }
        }
        finally { Check(CloseWindowStation(station) != 0); }
        Console.WriteLine("PASS private Windows clipboard worker");
        return 0;
    }
    internal static int Verify(bool write)
    {
        using var app = new Application(new Assets());
        var window = app.OpenWindow(new WindowOptions { Page = "probe.html" });
        Exception? failure = null;
        bool finished = false;
        app.Dispatcher.Post(async () =>
        {
            try
            {
                await window.WaitForOpenAsync();
                if (write && await window.Clipboard.GetTextAsync() != null) throw new InvalidDataException("Expected absent format");
                using (var release = new ManualResetEventSlim())
                {
                    var acquired = new TaskCompletionSource(TaskCreationOptions.RunContinuationsAsynchronously);
                    var holder = Task.Run(() =>
                    {
                        try { Check(OpenClipboard(0) != 0); }
                        catch (Exception error) { acquired.SetException(error); throw; }
                        try { acquired.SetResult(); release.Wait(TimeSpan.FromSeconds(10)); }
                        finally { Check(CloseClipboard() != 0); }
                    });
                    try
                    {
                        await acquired.Task;
                        try { await window.Clipboard.GetTextAsync(); throw new InvalidDataException("Locked clipboard reported success"); }
                        catch (DomleafException error) when (error.Code == DomleafErrorCode.PlatformFailure && error.NativeErrorCode == 5 && error.Message.Length > 0) {}
                    }
                    finally { release.Set(); await holder; }
                }
                if (write)
                foreach (var value in Samples)
                {
                    await window.Clipboard.SetTextAsync(value);
                    if (await window.Clipboard.GetTextAsync() != value) throw new InvalidDataException("Clipboard roundtrip");
                }
                using var cancel = new CancellationTokenSource();
                var read = window.Clipboard.GetTextAsync(cancel.Token);
                cancel.Cancel();
                try { await read; throw new InvalidDataException("Clipboard cancellation lost"); }
                catch (OperationCanceledException) when (read.IsCanceled) {}
                finished = true;
            }
            catch (Exception error) { failure = error; }
            finally { app.Quit(); }
        });
        app.Run();
        if (failure != null) throw new InvalidDataException("Private clipboard integration", failure);
        if (!finished) throw new InvalidOperationException("No terminal clipboard result");
        if (!write)
        {
            Check(OpenClipboard(0) != 0);
            Check(CloseClipboard() != 0);
            Console.WriteLine("PASS locked clipboard read returned native access denied, cancellation and handle release");
        }
        return 0;
    }
}
