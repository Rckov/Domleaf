using System.ComponentModel;
using System.Diagnostics;
using System.Runtime.InteropServices;

namespace Domleaf.Handbook.Services;

internal static unsafe partial class FileShell
{
    internal static string? ChooseFolder(string title)
    {
        const uint apartmentThreaded = 2;
        nint item = 0;
        nint path = 0;
        Marshal.ThrowExceptionForHR(CoInitializeEx(0, apartmentThreaded));
        try
        {
            const uint fileSystemFolders = 0x0001;
            const uint editableDialog = 0x0050;
            const uint hideNewFolder = 0x0200;
            char* displayName = stackalloc char[260];
            fixed (char* caption = title)
            {
                BrowseInfo info = new()
                {
                    Owner = GetActiveWindow(),
                    DisplayName = displayName,
                    Title = caption,
                    Flags = fileSystemFolders | editableDialog | hideNewFolder
                };
                item = SHBrowseForFolderW(ref info);
            }

            if (item == 0)
            {
                return null;
            }

            const uint fileSystemPath = 0x80058000;
            Marshal.ThrowExceptionForHR(SHGetNameFromIDList(item, fileSystemPath, out path));
            return Marshal.PtrToStringUni(path);
        }
        finally
        {
            Marshal.FreeCoTaskMem(path);
            Marshal.FreeCoTaskMem(item);
            CoUninitialize();
        }
    }

    internal static void CreateFolder(string path)
    {
        if (CreateDirectoryW(path, 0) == 0)
        {
            throw new Win32Exception(Marshal.GetLastPInvokeError());
        }
    }

    internal static void OpenFile(string path)
    {
        using Process? process = Process.Start(new ProcessStartInfo(path) { UseShellExecute = true });
    }

    internal static void Recycle(string path)
    {
        if (!Path.IsPathFullyQualified(path) || path.AsSpan().ContainsAny('*', '?', '\0'))
        {
            throw new ArgumentException("Expected the absolute path of a single item.", nameof(path));
        }

        const uint delete = 3;
        const ushort allowUndo = 0x0040;
        const ushort noConfirmation = 0x0010;
        const ushort warnOnPermanentDelete = 0x4000;
        fixed (char* source = path + '\0')
        {
            FileOperation operation = new()
            {
                Owner = GetActiveWindow(),
                Function = delete,
                From = source,
                Flags = allowUndo | noConfirmation | warnOnPermanentDelete
            };
            int error = SHFileOperationW(ref operation);
            if (operation.Aborted != 0)
            {
                throw new OperationCanceledException();
            }

            if (error != 0)
            {
                throw new IOException(new Win32Exception(error).Message);
            }
        }
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct BrowseInfo
    {
        internal nint Owner;
        internal nint Root;
        internal char* DisplayName;
        internal char* Title;
        internal uint Flags;
        internal nint Callback;
        internal nint Parameter;
        internal int Image;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct FileOperation
    {
        internal nint Owner;
        internal uint Function;
        internal char* From;
        internal char* To;
        internal ushort Flags;
        internal int Aborted;
        internal nint NameMappings;
        internal char* ProgressTitle;
    }

    [LibraryImport("user32.dll")]
    private static partial nint GetActiveWindow();

    [LibraryImport("ole32.dll")]
    private static partial int CoInitializeEx(nint reserved, uint apartment);

    [LibraryImport("ole32.dll")]
    private static partial void CoUninitialize();

    [LibraryImport("shell32.dll")]
    private static partial nint SHBrowseForFolderW(ref BrowseInfo info);

    [LibraryImport("shell32.dll")]
    private static partial int SHGetNameFromIDList(nint item, uint nameType, out nint name);

    [LibraryImport("kernel32.dll", StringMarshalling = StringMarshalling.Utf16, SetLastError = true)]
    private static partial int CreateDirectoryW(string path, nint securityAttributes);

    [LibraryImport("shell32.dll")]
    private static partial int SHFileOperationW(ref FileOperation operation);
}