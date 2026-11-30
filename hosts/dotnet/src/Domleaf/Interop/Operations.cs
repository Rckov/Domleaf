using System.Runtime.InteropServices;
using System.Text;
using Domleaf.Desktop;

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
}

[StructLayout(LayoutKind.Sequential)]
internal struct NativeCapabilities
{
    internal ulong Available;
    internal byte CanDisableOverwriteConfirmation;
}

internal static unsafe partial class NativeMethods
{
    [LibraryImport(Library, EntryPoint = "domleaf_get_capabilities")]
    internal static partial uint GetCapabilities(nint engine, NativeCompletion callbacks, ulong* operation);

    [LibraryImport(Library, EntryPoint = "domleaf_operation_cancel")]
    internal static partial uint CancelOperation(nint engine, ulong operation);

    [LibraryImport(Library, EntryPoint = "domleaf_dispatch")]
    internal static partial uint Dispatch(nint engine, NativeCompletion callbacks, ulong* operation);

    [LibraryImport(Library, EntryPoint = "domleaf_clipboard_get_text")]
    internal static partial uint ClipboardGetText(nint engine, ulong owner, NativeCompletion callbacks, ulong* operation);

    [LibraryImport(Library, EntryPoint = "domleaf_clipboard_set_text")]
    internal static partial uint ClipboardSetText(nint engine, ulong owner, NativeStringView text,
                                                  NativeCompletion callbacks, ulong* operation);
}

internal sealed unsafe partial class NativeCore
{
    private readonly object _operationGate = new();
    private delegate uint Submit(nint engine, NativeCompletion callbacks, ulong* id);
    private delegate T ReadResult<T>(void* value);

    internal Task DispatchAsync(Action run, CancellationToken token) =>
        SubmitOperation(NativeMethods.Dispatch, _ => { run(); return true; }, token);

    internal Task<string?> ReadClipboardAsync(ulong window, CancellationToken token) =>
        SubmitOperation<string?>((engine, callbacks, id) => NativeMethods.ClipboardGetText(engine, window, callbacks, id),
            static value => value == null ? null : ValueMarshaller.Decode(*(NativeStringView*)value), token);

    internal Task WriteClipboardAsync(ulong window, string text, CancellationToken token) =>
        SubmitOperation((engine, callbacks, id) =>
        {
            using Utf8String input = new(text);
            return NativeMethods.ClipboardSetText(engine, window, input.View, callbacks, id);
        }, static _ => true, token);

    internal Task<PlatformCapabilities> GetCapabilitiesAsync(CancellationToken token) =>
        SubmitOperation<PlatformCapabilities>(NativeMethods.GetCapabilities, static value =>
        {
            NativeCapabilities snapshot = *(NativeCapabilities*)value;
            return new PlatformCapabilities(snapshot.Available, snapshot.CanDisableOverwriteConfirmation != 0);
        }, token);

    private Task<T> SubmitOperation<T>(Submit submit, ReadResult<T> read, CancellationToken token)
    {
        if (token.IsCancellationRequested)
            return DomleafOperationCanceledException.CanceledTask<T>(
                new DomleafOperationCanceledException(CancellationReason.Requested, token));
        var operation = new Operation<T>(this, read, token);
        GCHandle root = GCHandle.Alloc(operation);
        NativeCompletion callbacks = new() { Context = GCHandle.ToIntPtr(root), Complete = &Complete, Release = &Release };
        ulong id = 0;
        try { Check(submit(_handle, callbacks, &id)); }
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
                    if (core._handle != 0) Check(NativeMethods.CancelOperation(core._handle, id));
                }
            });
            lock (_gate)
            {
                if (_released) registration.Unregister();
                else _registration = registration;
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
                        Completion.SetException(new DomleafException(result.Error, message));
                        break;
                    default:
                        throw new InvalidDataException("Invalid native operation outcome.");
                }
            }
            catch (Exception error) { Completion.TrySetException(error); }
        }
    }

    [UnmanagedCallersOnly]
    private static void Complete(nint context, ulong id, NativeOperationResult* result) =>
        ((Operation)GCHandle.FromIntPtr(context).Target!).Finish(*result);

    [UnmanagedCallersOnly]
    private static void Release(nint context)
    {
        var root = GCHandle.FromIntPtr(context);
        ((Operation)root.Target!).Released();
        root.Free();
    }
}
