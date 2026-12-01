using System.Runtime.InteropServices;
using Domleaf.Dialogs;
using Domleaf.Storage;
using Domleaf.Windowing;
using Microsoft.Win32.SafeHandles;

namespace Domleaf.Interop;

internal enum StreamOperationKind : uint
{
    Read = 1,
    Write = 2,
    Flush = 3
}

[StructLayout(LayoutKind.Sequential)]
internal struct NativeItemInfo
{
    internal NativeStringView Name, Uri, LocalPath;
    internal uint Kind;
}
[StructLayout(LayoutKind.Sequential)]
internal unsafe struct NativeFileFilter
{
    internal NativeStringView Name;
    internal NativeStringView* Extensions;
    internal nuint ExtensionCount;
    internal NativeStringView* MimeTypes;
    internal nuint MimeCount;
}
[StructLayout(LayoutKind.Sequential)]
internal unsafe struct NativePickerOptions
{
    internal uint Kind;
    internal byte Multiple, Overwrite;
    internal NativeStringView Title, Filename, Extension;
    internal nint Folder;
    internal NativeFileFilter* Filters;
    internal nuint FilterCount;
}
[StructLayout(LayoutKind.Sequential)]
internal unsafe struct NativeStorageItems
{
    internal nint* Data; internal nuint Length;
}

internal sealed class ItemHandle : SafeHandleZeroOrMinusOneIsInvalid
{
    internal ItemHandle(nint borrowed) : base(true) { NativeMethods.ItemRetain(borrowed); SetHandle(borrowed); }
    protected override bool ReleaseHandle()
    {
        NativeMethods.ItemRelease(handle);
        return true;
    }
}
internal sealed class StreamHandle : SafeHandleZeroOrMinusOneIsInvalid
{
    internal StreamHandle(nint borrowed) : base(true) { NativeMethods.StreamRetain(borrowed); SetHandle(borrowed); }
    protected override bool ReleaseHandle()
    {
        NativeMethods.StreamRelease(handle);
        return true;
    }
}
internal static unsafe partial class NativeMethods
{
    [LibraryImport(Library, EntryPoint = "domleaf_pick")]
    internal static partial uint Pick(
        nint engine,
        ulong owner,
        NativePickerOptions* options,
        NativeCompletion callback,
        ulong* id);
    [LibraryImport(Library, EntryPoint = "domleaf_storage_item_info")]
    internal static partial uint ItemInfo(ItemHandle handle, NativeItemInfo* info);
    [LibraryImport(Library, EntryPoint = "domleaf_storage_item_retain")]
    internal static partial void ItemRetain(nint item);
    [LibraryImport(Library, EntryPoint = "domleaf_storage_item_release")]
    internal static partial void ItemRelease(nint item);
    [LibraryImport(Library, EntryPoint = "domleaf_storage_open")]
    internal static partial uint StorageOpen(
        nint engine,
        ItemHandle item,
        uint mode,
        NativeCompletion callback,
        ulong* id);
    [LibraryImport(Library, EntryPoint = "domleaf_stream_retain")]
    internal static partial void StreamRetain(nint stream);
    [LibraryImport(Library, EntryPoint = "domleaf_stream_release")]
    internal static partial void StreamRelease(nint stream);
    [LibraryImport(Library, EntryPoint = "domleaf_stream_io")]
    internal static partial uint StreamIo(
        StreamHandle stream,
        StreamOperationKind kind,
        byte* data,
        nuint length,
        nuint* count);
    [LibraryImport(Library, EntryPoint = "domleaf_stream_submit")]
    internal static partial uint StreamSubmit(
        StreamHandle stream,
        StreamOperationKind kind,
        byte* data,
        nuint length,
        NativeCompletion callbacks,
        nint* operation);
    [LibraryImport(Library, EntryPoint = "domleaf_stream_operation_cancel")]
    internal static partial void IoCancel(nint operation);
    [LibraryImport(Library, EntryPoint = "domleaf_stream_operation_release")]
    internal static partial void IoRelease(nint operation);
    [LibraryImport(Library, EntryPoint = "domleaf_stream_close")]
    internal static partial uint StreamClose(StreamHandle stream, NativeCompletion* callbacks);
}

internal unsafe partial class NativeCore
{
    internal Task<Stream> OpenStorage(ItemHandle handle, uint mode, CancellationToken token)
    {
        return SubmitOperation<Stream>((engine, callback, id) => NativeMethods.StorageOpen(engine, handle, mode, callback, id),
            value => new StorageStream(new StreamHandle((nint)value), mode != 0), token);
    }

    internal Task<IReadOnlyList<T>> PickItems<T>(
        Window window,
        uint kind,
        string? title,
        bool multiple,
        IStorageFolder? folder,
        IReadOnlyList<FileTypeFilter> filters,
        string? filename,
        string? extension,
        bool overwrite,
        CancellationToken token) where T : IStorageItem
    {
        ArgumentNullException.ThrowIfNull(filters);
        ItemHandle? folderHandle = null;
        if (folder != null)
        {
            if (folder is not StorageFolder supplied || supplied.Application != window.OpenApplication)
            {
                throw new ArgumentException("The folder must belong to this application.", nameof(folder));
            }

            ObjectDisposedException.ThrowIf(supplied.Handle.IsClosed, supplied);
            folderHandle = supplied.Handle;
        }
        using var memory = new PickerMemory();
        var values = new NativeFileFilter[filters.Count];
        for (int i = 0; i < values.Length; i++)
        {
            var filter = filters[i] ?? throw new ArgumentException("Null file filter.", nameof(filters));
            var extensions = memory.Strings(filter.Extensions);
            var types = memory.Strings(filter.MimeTypes);
            values[i] = new NativeFileFilter
            {
                Name = memory.Text(filter.DisplayName),
                Extensions = memory.Pin(extensions),
                ExtensionCount = (nuint)extensions.Length,
                MimeTypes = memory.Pin(types),
                MimeCount = (nuint)types.Length
            };
        }
        var options = new NativePickerOptions
        {
            Kind = kind,
            Multiple = multiple ? (byte)1 : (byte)0,
            Overwrite = overwrite ? (byte)1 : (byte)0,
            Title = memory.Text(title),
            Filename = memory.Text(filename),
            Extension = memory.Text(extension),
            Filters = memory.Pin(values),
            FilterCount = (nuint)values.Length
        };
        bool held = false;
        try
        {
            folderHandle?.DangerousAddRef(ref held);
            options.Folder = folderHandle?.DangerousGetHandle() ?? 0;
            return SubmitOperation<IReadOnlyList<T>>((engine, callback, id) =>
            {
                var local = options;
                return NativeMethods.Pick(engine, window.Id, &local, callback, id);
            }, value =>
            {
                var list = *(NativeStorageItems*)value;
                var result = new List<T>(checked((int)list.Length));
                try
                {
                    for (int i = 0; i < (int)list.Length; i++)
                    {
                        result.Add((T)(IStorageItem)StorageItem.FromBorrowed(window.OpenApplication, list.Data[i]));
                    }

                    return result.AsReadOnly();
                }
                catch { foreach (var item in result) { item.Dispose(); } throw; }
            }, token);
        }
        finally
        {
            if (held)
            {
                folderHandle!.DangerousRelease();
            }
        }
    }

    private sealed class PickerMemory : IDisposable
    {
        private readonly List<Utf8String> _strings = [];
        private readonly List<GCHandle> _pins = [];
        internal NativeStringView Text(string? value)
        {
            var text = new Utf8String(value);
            _strings.Add(text);
            return text.View;
        }
        internal NativeStringView[] Strings(IReadOnlyList<string> values)
        {
            ArgumentNullException.ThrowIfNull(values);
            var result = new NativeStringView[values.Count];
            for (int i = 0; i < result.Length; i++)
            {
                result[i] = Text(values[i]);
            }

            return result;
        }
        internal T* Pin<T>(T[] array) where T : unmanaged
        {
            if (array.Length == 0)
            {
                return null;
            }

            var handle = GCHandle.Alloc(array, GCHandleType.Pinned);
            _pins.Add(handle);
            return (T*)handle.AddrOfPinnedObject();
        }
        public void Dispose()
        {
            foreach (var handle in _pins)
            {
                handle.Free();
            }

            foreach (var text in _strings)
            {
                text.Dispose();
            }
        }
    }
}