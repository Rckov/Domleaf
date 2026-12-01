using System.Runtime.InteropServices;
using System.Text;
using Domleaf.Desktop;
using Domleaf.Dom;
using Domleaf.Dialogs;

namespace Domleaf.Interop;

[StructLayout(LayoutKind.Sequential)]
internal unsafe struct NativeCompletion
{
    internal nint Context;
    internal delegate* unmanaged<nint, ulong, NativeOperationResult*, void> Complete;
    internal delegate* unmanaged<nint, void> Release;
}

[StructLayout(LayoutKind.Sequential)]
internal unsafe struct NativeOperationResult
{
    internal uint Outcome;
    internal CancellationReason Reason;
    internal DomleafErrorCode Error;
    internal NativeStringView Message;
    internal void* Value;
    internal long NativeError;
    internal byte HasNativeError;
    internal readonly long? NativeCode => HasNativeError == 0 ? null : NativeError;
}

[StructLayout(LayoutKind.Sequential)]
internal struct NativeCapabilities
{
    internal ulong Available;
    internal byte CanDisableOverwriteConfirmation;
}

[StructLayout(LayoutKind.Sequential)]
internal struct NativeMessageOptions
{
    internal NativeStringView Title, Text;
    internal MessageButtons Buttons;
    internal MessageResult DefaultButton;
}

internal static unsafe partial class NativeMethods
{
    [LibraryImport(Library, EntryPoint = "domleaf_desktop_open_uri")]
    internal static partial uint OpenUri(
        nint engine,
        NativeStringView uri,
        NativeCompletion callbacks,
        ulong* operation);
    [LibraryImport(Library, EntryPoint = "domleaf_desktop_open_item")]
    internal static partial uint OpenItem(
        nint engine,
        ItemHandle item,
        NativeCompletion callbacks,
        ulong* operation);
    [LibraryImport(Library, EntryPoint = "domleaf_desktop_reveal")]
    internal static partial uint Reveal(
        nint engine,
        ItemHandle item,
        NativeCompletion callbacks,
        ulong* operation);
    [LibraryImport(Library, EntryPoint = "domleaf_show_message")]
    internal static partial uint ShowMessage(
        nint engine,
        ulong owner,
        NativeMessageOptions* options,
        NativeCompletion callbacks,
        ulong* operation);

    [LibraryImport(Library, EntryPoint = "domleaf_get_capabilities")]
    internal static partial uint GetCapabilities(nint engine, NativeCompletion callbacks, ulong* operation);

    [LibraryImport(Library, EntryPoint = "domleaf_operation_cancel")]
    internal static partial uint CancelOperation(nint engine, ulong operation);

    [LibraryImport(Library, EntryPoint = "domleaf_dispatch")]
    internal static partial uint Dispatch(nint engine, NativeCompletion callbacks, ulong* operation);

    [LibraryImport(Library, EntryPoint = "domleaf_clipboard_get_text")]
    internal static partial uint ClipboardGetText(
        nint engine,
        ulong owner,
        NativeCompletion callbacks,
        ulong* operation);

    [LibraryImport(Library, EntryPoint = "domleaf_clipboard_set_text")]
    internal static partial uint ClipboardSetText(
        nint engine,
        ulong owner,
        NativeStringView text,
        NativeCompletion callbacks,
        ulong* operation);
}

internal unsafe partial class NativeCore
{
    internal Task OpenUri(string uri, CancellationToken token)
    {
        return SubmitOperation((engine, callbacks, id) =>
        {
            using Utf8String text = new(uri);
            return NativeMethods.OpenUri(engine, text.View, callbacks, id);
        }, static _ => true, token);
    }

    internal Task OpenItem(ItemHandle item, CancellationToken token)
    {
        return SubmitOperation((engine, callbacks, id) => NativeMethods.OpenItem(engine, item, callbacks, id), static _ => true, token);
    }

    internal Task<RevealResult> Reveal(ItemHandle item, CancellationToken token)
    {
        return SubmitOperation((engine, callbacks, id) => NativeMethods.Reveal(engine, item, callbacks, id), static value => *(RevealResult*)value, token);
    }

    private readonly object _operationGate = new();
    private delegate uint Submit(nint engine, NativeCompletion callbacks, ulong* id);
    private delegate T ReadResult<T>(void* value);

    internal Task<T> UpdateDomAsync<T>(ulong window, Func<Document, T> update, CancellationToken token)
    {
        return SubmitOperation((engine, callbacks, id) => NativeMethods.UpdateDom(engine, window, callbacks, id), value =>
        {
            var document = new Document((nint)value);
            try
            {
                return update(document);
            }
            finally { document.End(); }
        }, token);
    }

    internal Task<MessageResult> ShowMessage(ulong owner, MessageOptions options, CancellationToken token)
    {
        return SubmitOperation((engine, callbacks, id) =>
        {
            using Utf8String title = new(options.Title);
            using Utf8String text = new(options.Text);
            NativeMessageOptions input = new()
            {
                Title = title.View,
                Text = text.View,
                Buttons = options.Buttons,
                DefaultButton = options.DefaultButton ?? 0
            };
            return NativeMethods.ShowMessage(engine, owner, &input, callbacks, id);
        }, static value => *(MessageResult*)value, token);
    }

    internal Task<bool> RequestClose(ulong window)
    {
        return SubmitOperation(
        (engine, callbacks, id) => NativeMethods.RequestClose(engine, window, callbacks, id), static value => *(byte*)value != 0, default);
    }

    internal Task<bool> RequestExit()
    {
        return SubmitOperation(NativeMethods.RequestExit, static value => *(byte*)value != 0, default);
    }

    internal Task DispatchAsync(Action run, CancellationToken token)
    {
        return SubmitOperation(NativeMethods.Dispatch, _ => { run(); return true; }, token);
    }

    internal Task<string?> ReadClipboardAsync(ulong window, CancellationToken token)
    {
        return SubmitOperation<string?>((engine, callbacks, id) => NativeMethods.ClipboardGetText(engine, window, callbacks, id),
            static value => value == null ? null : ValueMarshaller.Decode(*(NativeStringView*)value), token);
    }

    internal Task WriteClipboardAsync(ulong window, string text, CancellationToken token)
    {
        return SubmitOperation((engine, callbacks, id) =>
        {
            using Utf8String input = new(text);
            return NativeMethods.ClipboardSetText(engine, window, input.View, callbacks, id);
        }, static _ => true, token);
    }

    internal Task<PlatformCapabilities> GetCapabilitiesAsync(CancellationToken token)
    {
        return SubmitOperation<PlatformCapabilities>(NativeMethods.GetCapabilities, static value =>
        {
            NativeCapabilities snapshot = *(NativeCapabilities*)value;
            return new PlatformCapabilities(snapshot.Available, snapshot.CanDisableOverwriteConfirmation != 0);
        }, token);
    }

    private Task<T> SubmitOperation<T>(Submit submit, ReadResult<T> read, CancellationToken token)
    {
        if (token.IsCancellationRequested)
        {
            return DomleafOperationCanceledException.CanceledTask<T>(
                new DomleafOperationCanceledException(CancellationReason.Requested, token));
        }

        var operation = new Operation<T>(this, read, token);
        GCHandle root = GCHandle.Alloc(operation);
        NativeCompletion callbacks = new()
        {
            Context = GCHandle.ToIntPtr(root),
            Complete = &Complete,
            Release = &Release
        };
        ulong id = 0;
        try
        {
            Check(submit(_handle, callbacks, &id));
        }
        catch { root.Free(); throw; }
        operation.Register(id);
        return operation.Completion.Task;
    }

    private abstract class Operation(NativeCore core, CancellationToken token)
    {
        protected CancellationToken Token { get; } = token;
        private CancellationTokenRegistration _registration;
        private readonly object _gate = new();
        private bool _released;
        internal abstract void Finish(NativeOperationResult result);

        internal void Register(ulong id)
        {
            var registration = Token.Register(() =>
            {
                lock (core._operationGate)
                {
                    if (core._handle != 0)
                    {
                        Check(NativeMethods.CancelOperation(core._handle, id));
                    }
                }
            });
            lock (_gate)
            {
                if (_released)
                {
                    registration.Unregister();
                }
                else
                {
                    _registration = registration;
                }
            }
        }

        internal void Released()
        {
            lock (_gate)
            {
                _released = true;
                _registration.Unregister();
            }
        }
    }

    private sealed class Operation<T>(NativeCore core, ReadResult<T> read, CancellationToken token)
        : Operation(core, token)
    {
        internal readonly TaskCompletionSource<T> Completion = new(TaskCreationOptions.RunContinuationsAsynchronously);

        internal override void Finish(NativeOperationResult result)
        {
            try
            {
                switch (result.Outcome)
                {
                    case 1:
                        Completion.SetResult(read(result.Value));
                        break;
                    case 2:
                        var canceled = new DomleafOperationCanceledException(result.Reason,
                            result.Reason == CancellationReason.Requested ? Token : new CancellationToken(true));
                        Completion.SetFromTask(DomleafOperationCanceledException.CanceledTask<T>(canceled));
                        break;
                    case 3:
                        string message = Encoding.UTF8.GetString(result.Message.Data, checked((int)result.Message.Length));
                        Completion.SetException(new DomleafException(result.Error, message, result.NativeCode));
                        break;
                    default:
                        throw new InvalidDataException("Invalid native operation outcome.");
                }
            }
            catch (Exception error) { Completion.TrySetException(error); }
        }
    }

    [UnmanagedCallersOnly]
    private static void Complete(nint context, ulong id, NativeOperationResult* result)
    {
        ((Operation)GCHandle.FromIntPtr(context).Target!).Finish(*result);
    }

    [UnmanagedCallersOnly]
    private static void Release(nint context)
    {
        var root = GCHandle.FromIntPtr(context);
        ((Operation)root.Target!).Released();
        root.Free();
    }
}