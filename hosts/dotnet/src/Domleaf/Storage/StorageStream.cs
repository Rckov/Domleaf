using System.Runtime.InteropServices;
using Domleaf.Interop;

namespace Domleaf.Storage;

internal sealed class StorageStream(StreamHandle handle, bool write) : Stream
{
    private readonly Lock _gate = new();
    private Task? _closed;
    public override bool CanRead => !write && !handle.IsClosed;
    public override bool CanWrite => write && !handle.IsClosed;
    public override bool CanSeek => false;
    public override long Length => throw new NotSupportedException();
    public override long Position
    {
        get => throw new NotSupportedException();
        set => throw new NotSupportedException();
    }
    public override long Seek(long offset, SeekOrigin origin)
    {
        throw new NotSupportedException();
    }

    public override void SetLength(long value)
    {
        throw new NotSupportedException();
    }

    private void Verify(StreamOperationKind kind)
    {
        ObjectDisposedException.ThrowIf(handle.IsClosed, this);
        if (kind == StreamOperationKind.Read && write || kind == StreamOperationKind.Write && !write)
        {
            throw new NotSupportedException("Invalid stream direction.");
        }
    }
    public override int Read(byte[] buffer, int offset, int count)
    {
        ValidateBufferArguments(buffer, offset, count);
        return Read(buffer.AsSpan(offset, count));
    }
    public override unsafe int Read(Span<byte> buffer)
    {
        Verify(StreamOperationKind.Read);
        nuint read = 0;
        fixed (byte* data = buffer)
        {
            NativeCore.Check(NativeMethods.StreamIo(handle, StreamOperationKind.Read, data, (nuint)buffer.Length, &read));
        }

        return checked((int)read);
    }
    public override void Write(byte[] buffer, int offset, int count)
    {
        ValidateBufferArguments(buffer, offset, count);
        Write(buffer.AsSpan(offset, count));
    }
    public override unsafe void Write(ReadOnlySpan<byte> buffer)
    {
        Verify(StreamOperationKind.Write);
        nuint count = 0;
        fixed (byte* data = buffer)
        {
            NativeCore.Check(NativeMethods.StreamIo(handle, StreamOperationKind.Write, data, (nuint)buffer.Length, &count));
        }
    }
    public override unsafe void Flush()
    {
        Verify(StreamOperationKind.Flush);
        nuint count = 0;
        NativeCore.Check(NativeMethods.StreamIo(handle, StreamOperationKind.Flush, null, 0, &count));
    }

    public override unsafe ValueTask<int> ReadAsync(Memory<byte> buffer, CancellationToken cancellationToken = default)
    {
        Verify(StreamOperationKind.Read);
        return new(Submit(StreamOperationKind.Read, null, buffer.Length, buffer, cancellationToken));
    }
    public override Task<int> ReadAsync(
        byte[] buffer,
        int offset,
        int count,
        CancellationToken cancellationToken)
    {
        ValidateBufferArguments(buffer, offset, count);
        return ReadAsync(buffer.AsMemory(offset, count), cancellationToken).AsTask();
    }
    public override unsafe ValueTask WriteAsync(ReadOnlyMemory<byte> buffer, CancellationToken cancellationToken = default)
    {
        Verify(StreamOperationKind.Write);
        fixed (byte* data = buffer.Span)
        {
            return new(Submit(StreamOperationKind.Write, data, buffer.Length, default, cancellationToken));
        }
    }
    public override Task WriteAsync(
        byte[] buffer,
        int offset,
        int count,
        CancellationToken cancellationToken)
    {
        ValidateBufferArguments(buffer, offset, count);
        return WriteAsync(buffer.AsMemory(offset, count), cancellationToken).AsTask();
    }
    public override unsafe Task FlushAsync(CancellationToken cancellationToken)
    {
        Verify(StreamOperationKind.Flush);
        return Submit(StreamOperationKind.Flush, null, 0, default, cancellationToken);
    }

    private unsafe Task<int> Submit(
        StreamOperationKind kind,
        byte* data,
        int length,
        Memory<byte> destination,
        CancellationToken token)
    {
        if (token.IsCancellationRequested)
        {
            return DomleafOperationCanceledException.CanceledTask<int>(new DomleafOperationCanceledException(CancellationReason.Requested, token));
        }

        var io = new Io(handle, destination, token);
        var callbacks = io.Root();
        nint operation = 0;
        try
        {
            NativeCore.Check(NativeMethods.StreamSubmit(handle, kind, data, (nuint)length, callbacks, &operation));
        }
        catch
        {
            GCHandle.FromIntPtr(callbacks.Context).Free();
            throw;
        }
        io.Register(operation);
        return io.Completion.Task;
    }

    protected override void Dispose(bool disposing)
    {
        if (disposing)
        {
            BeginClose();
        }

        base.Dispose(disposing);
    }
    public override async ValueTask DisposeAsync()
    {
        var task = BeginClose();
        await base.DisposeAsync().ConfigureAwait(false);
        await task.ConfigureAwait(false);
    }
    private unsafe Task BeginClose()
    {
        lock (_gate)
        {
            if (_closed != null)
            {
                return _closed;
            }

            var io = new Io(handle, default, default);
            var callbacks = io.Root();
            try
            {
                NativeCore.Check(NativeMethods.StreamClose(handle, &callbacks));
            }
            catch
            {
                GCHandle.FromIntPtr(callbacks.Context).Free();
                throw;
            }
            handle.Dispose();
            return _closed = io.Completion.Task;
        }
    }

    private sealed unsafe class Io(StreamHandle stream, Memory<byte> destination, CancellationToken token)
    {
        // Finalizing the last stream reference cancels queued I/O, even if its task is still awaited.
        private readonly StreamHandle _stream = stream;
        private readonly Lock _gate = new();
        private CancellationTokenRegistration _registration;
        private nint _operation;
        private bool _released;
        internal readonly TaskCompletionSource<int> Completion = new(TaskCreationOptions.RunContinuationsAsynchronously);

        internal NativeCompletion Root()
        {
            return new()
            {
                Context = GCHandle.ToIntPtr(GCHandle.Alloc(this)),
                Complete = &Finish,
                Release = &Release
            };
        }

        internal void Register(nint operation)
        {
            lock (_gate)
            {
                if (_released)
                {
                    NativeMethods.IoRelease(operation);
                    return;
                }
                _operation = operation;
                _registration = token.Register(Cancel);
            }
        }
        private void Cancel()
        {
            lock (_gate)
            {
                if (_operation != 0)
                {
                    NativeMethods.IoCancel(_operation);
                }
            }
        }
        [UnmanagedCallersOnly]
        private static void Finish(nint context, ulong id, NativeOperationResult* result)
        {
            var io = (Io)GCHandle.FromIntPtr(context).Target!;
            try
            {
                io.Finish(*result);
            }
            catch (Exception error)
            {
                io.Completion.TrySetException(error);
            }
        }
        private void Finish(NativeOperationResult result)
        {
            if (result.Outcome == 2)
            {
                var error = new DomleafOperationCanceledException(result.Reason, token.IsCancellationRequested ? token : new CancellationToken(true));
                Completion.SetFromTask(DomleafOperationCanceledException.CanceledTask<int>(error));
            }
            else if (result.Outcome == 3)
            {
                Completion.SetException(new DomleafException(result.Error, ValueMarshaller.Decode(result.Message), result.NativeCode));
            }
            else if (result.Outcome != 1)
            {
                Completion.SetException(new InvalidDataException("Invalid I/O completion."));
            }
            else if (result.Value == null)
            {
                Completion.SetResult(0);
            }
            else
            {
                var bytes = *(NativeStringView*)result.Value;
                var length = checked((int)bytes.Length);
                new ReadOnlySpan<byte>(bytes.Data, length).CopyTo(destination.Span);
                Completion.SetResult(length);
            }
        }
        [UnmanagedCallersOnly]
        private static void Release(nint context)
        {
            var root = GCHandle.FromIntPtr(context);
            var io = (Io)root.Target!;
            lock (io._gate)
            {
                io._released = true;
                io._registration.Unregister();
                if (io._operation != 0)
                {
                    NativeMethods.IoRelease(io._operation);
                    io._operation = 0;
                }
            }
            root.Free();
            GC.KeepAlive(io._stream);
        }
    }
}