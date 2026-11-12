using System.Diagnostics;
using Microsoft.Win32;
using Taskmgr.Abstractions;
using Taskmgr.Models.Startup;

namespace Taskmgr.Services;

internal class StartupService : IStartupService
{
    private const string RunKey = @"Software\Microsoft\Windows\CurrentVersion\Run";

    public IReadOnlyList<StartupEntry> Read()
    {
        List<StartupEntry> entries = [];
        ReadRegistry(
            entries,
            RegistryHive.CurrentUser,
            RegistryView.Registry64,
            StartupScope.CurrentUser);
        ReadRegistry(
            entries,
            RegistryHive.LocalMachine,
            RegistryView.Registry64,
            StartupScope.AllUsers);
        ReadRegistry(
            entries,
            RegistryHive.LocalMachine,
            RegistryView.Registry32,
            StartupScope.AllUsers32);
        ReadFolder(entries, Environment.SpecialFolder.Startup, StartupScope.CurrentUser);
        ReadFolder(entries, Environment.SpecialFolder.CommonStartup, StartupScope.AllUsers);
        return entries;
    }

    public void OpenSettings()
    {
        Process.Start(new ProcessStartInfo("ms-settings:startupapps") { UseShellExecute = true })?.Dispose();
    }

    private void ReadRegistry(
        List<StartupEntry> entries,
        RegistryHive hive,
        RegistryView view,
        StartupScope scope)
    {
        try
        {
            using RegistryKey root = RegistryKey.OpenBaseKey(hive, view);
            using RegistryKey? key = root.OpenSubKey(RunKey);
            if (key is null)
            {
                return;
            }

            foreach (string name in key.GetValueNames())
            {
                if (key.GetValue(name) is string command)
                {
                    entries.Add(new StartupEntry(
                        name,
                        command,
                        key.Name,
                        scope));
                }
            }
        }
        catch (System.Security.SecurityException)
        {
        }
        catch (UnauthorizedAccessException)
        {
        }
    }

    private void ReadFolder(List<StartupEntry> entries, Environment.SpecialFolder folder, StartupScope scope)
    {
        string directory = Environment.GetFolderPath(folder);
        if (!Directory.Exists(directory))
        {
            return;
        }

        foreach (string path in Directory.EnumerateFiles(directory))
        {
            if (!Path.GetFileName(path).Equals("desktop.ini", StringComparison.OrdinalIgnoreCase))
            {
                entries.Add(new StartupEntry(
                    Path.GetFileNameWithoutExtension(path),
                    path,
                    directory,
                    scope));
            }
        }
    }
}