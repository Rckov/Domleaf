using System.Collections;
using System.Globalization;
using System.Runtime.InteropServices;
using System.Windows.Input;
using Domleaf.Binding;
using Domleaf.Binding.Generated;
using Domleaf.Dom;

namespace Domleaf.Interop;

internal sealed unsafe class HostCallbacks(Application application) : IDisposable
{
    private const byte Success = 1;
    private const byte Failure = 0;

    private readonly Application _application = application;
    private readonly ValueMarshaller _values = new(application.Objects);
    private string _error = string.Empty;

    public static NativeHostCallbacks CreateTable(nint userData)
    {
        return new()
        {
            UserData = userData,
            GetProperty = &GetProperty,
            SetProperty = &SetProperty,
            CanExecute = &CanExecute,
            Execute = &Execute,
            Convert = &Convert,
            ListLength = &ListLength,
            ListItem = &ListItem,
            Display = &Display,
            AreEqual = &AreEqual,
            CreateComponent = &CreateComponent,
            Retain = &Retain,
            Release = &Release,
            ErrorMessage = &ErrorMessage,
            LoadResource = &LoadResource,
            Report = &Report,
            DispatchPosted = &DispatchPosted,
            WindowEvent = &WindowEvent,
        };
    }

    public void Dispose()
    {
        _values.Dispose();
    }

    [UnmanagedCallersOnly]
    internal static void PreferencesChanged(nint context, NativePreferences value)
    {
        var host = From(context);
        try
        {
            host._application.PlatformPreferences.Notify(value.Snapshot());
        }
        catch (Exception error) { host._application.Fail(error); }
    }

    private ObjectRegistry Objects => _application.Objects;

    private static HostCallbacks From(nint userData)
    {
        HostCallbacks host = (HostCallbacks)GCHandle.FromIntPtr(userData).Target!;
        host._values.BeginCallback();
        return host;
    }

    [UnmanagedCallersOnly]
    private static byte GetProperty(
        nint userData,
        ulong target,
        NativeStringView name,
        NativeValue* result)
    {
        HostCallbacks host = From(userData);
        try
        {
            object model = host.Objects.Get(target);
            string property = ValueMarshaller.Decode(name);
            if (!ModelAccessors.For(model).TryGet(property, out object? value))
            {
                return host.Fail(new MissingMemberException(model.GetType().FullName, property), Diagnostics.DiagnosticCode.MissingProperty, property);
            }

            *result = host._values.ToNative(value);
            return Success;
        }
        catch (Exception exception)
        {
            return host.Fail(exception, Diagnostics.DiagnosticCode.BindingReadFailed, property: ValueMarshaller.Decode(name));
        }
    }

    [UnmanagedCallersOnly]
    private static byte SetProperty(
        nint userData,
        ulong target,
        NativeStringView name,
        NativeValue* value)
    {
        HostCallbacks host = From(userData);
        try
        {
            object model = host.Objects.Get(target);
            string property = ValueMarshaller.Decode(name);
            return ModelAccessors.For(model).TrySet(property, host._values.FromNative(value))
                ? Success
                : throw new InvalidOperationException(
                    $"'{model.GetType()}' has no writable property '{property}' that accepts the value.");
        }
        catch (Exception exception)
        {
            return host.Fail(exception, Diagnostics.DiagnosticCode.BindingWriteFailed, property: ValueMarshaller.Decode(name));
        }
    }

    [UnmanagedCallersOnly]
    private static byte CanExecute(
        nint userData,
        ulong command,
        NativeValue* parameter,
        byte* result)
    {
        HostCallbacks host = From(userData);
        try
        {
            *result = host.Command(command) is not ICommand executable
                || executable.CanExecute(host._values.FromNative(parameter)) ? (byte)1 : (byte)0;
            return Success;
        }
        catch (Exception exception)
        {
            return host.Fail(exception, Diagnostics.DiagnosticCode.CommandFailed);
        }
    }

    [UnmanagedCallersOnly]
    private static byte Execute(
        nint userData,
        ulong command,
        NativeValue* parameter,
        NativeEvent* nativeEvent,
        nint handle)
    {
        HostCallbacks host = From(userData);
        try
        {
            object handler = host.Command(command);
            switch (handler)
            {
                case Action<object?> action:
                    action(host._values.FromNative(parameter));
                    break;
                case IEventCommand when nativeEvent != null && handle != 0:
                case Action<DomEvent>:
                    if (nativeEvent == null || handle == 0)
                    {
                        throw new InvalidOperationException("The command has no DOM event context.");
                    }

                    Document document = new(handle);
                    DomEvent value = new(*nativeEvent, document, host._values.FromNative(parameter));
                    try
                    {
                        if (handler is IEventCommand eventCommand)
                        {
                            eventCommand.Execute(value.Parameter, value);
                        }
                        else
                        {
                            ((Action<DomEvent>)handler)(value);
                        }
                    }
                    finally
                    {
                        nativeEvent->DefaultPrevented = value.DefaultPrevented ? (byte)1 : (byte)0;
                        document.End();
                    }
                    break;
                case ICommand executable:
                    executable.Execute(host._values.FromNative(parameter));
                    break;
                case Action action:
                    action();
                    break;
            }
        }
        catch (Exception exception)
        {
            host._application.Fail(exception);
        }

        return Success;
    }

    [UnmanagedCallersOnly]
    private static byte Convert(
        nint userData,
        NativeStringView converter,
        NativeValue* value,
        NativeValue* result)
    {
        HostCallbacks host = From(userData);
        try
        {
            object? converted = host._application.Convert(ValueMarshaller.Decode(converter), host._values.FromNative(value));
            *result = host._values.ToNative(converted);
            return Success;
        }
        catch (Exception exception)
        {
            return host.Fail(exception, Diagnostics.DiagnosticCode.ConversionFailed);
        }
    }

    [UnmanagedCallersOnly]
    private static byte ListLength(nint userData, ulong target, long* result)
    {
        HostCallbacks host = From(userData);
        try
        {
            *result = host.Objects.Get(target) is IList list ? list.Count : -1;
            return Success;
        }
        catch (Exception exception)
        {
            return host.Fail(exception, Diagnostics.DiagnosticCode.BindingReadFailed);
        }
    }

    [UnmanagedCallersOnly]
    private static byte ListItem(
        nint userData,
        ulong target,
        ulong index,
        NativeValue* result)
    {
        HostCallbacks host = From(userData);
        try
        {
            IList list = (IList)host.Objects.Get(target);
            *result = host._values.ToNative(list[checked((int)index)]);
            return Success;
        }
        catch (Exception exception)
        {
            return host.Fail(exception, Diagnostics.DiagnosticCode.BindingReadFailed);
        }
    }

    [UnmanagedCallersOnly]
    private static byte Display(nint userData, ulong target, NativeStringView* result)
    {
        HostCallbacks host = From(userData);
        try
        {
            object model = host.Objects.Get(target);
            string text = model is IFormattable formattable
                ? formattable.ToString(null, CultureInfo.InvariantCulture)
                : model.ToString() ?? string.Empty;
            *result = host._values.Text(text);
            return Success;
        }
        catch (Exception exception)
        {
            return host.Fail(exception, Diagnostics.DiagnosticCode.ConversionFailed);
        }
    }

    [UnmanagedCallersOnly]
    private static byte AreEqual(
        nint userData,
        ulong left,
        ulong right,
        byte* result)
    {
        HostCallbacks host = From(userData);
        try
        {
            *result = Equals(host.Objects.Get(left), host.Objects.Get(right)) ? (byte)1 : (byte)0;
            return Success;
        }
        catch (Exception exception)
        {
            return host.Fail(exception, Diagnostics.DiagnosticCode.BindingReadFailed);
        }
    }

    [UnmanagedCallersOnly]
    private static byte CreateComponent(
        nint userData,
        NativeStringView tag,
        NativeAttribute* attributes,
        nuint attributesLength,
        NativeValue* result)
    {
        HostCallbacks host = From(userData);
        try
        {
            Dictionary<string, string> values =
                [with(capacity: (int)attributesLength, comparer: StringComparer.OrdinalIgnoreCase)];
            for (nuint index = 0; index < attributesLength; index++)
            {
                values[ValueMarshaller.Decode(attributes[index].Name)] = ValueMarshaller.Decode(attributes[index].Value);
            }

            object? model = host._application.CreateComponent(ValueMarshaller.Decode(tag), new ComponentContext(values));
            *result = host._values.ToNative(model);
            return Success;
        }
        catch (Exception exception)
        {
            return host.Fail(exception, Diagnostics.DiagnosticCode.BindingReadFailed);
        }
    }

    // An unknown id breaks the reference contract; the exception ends the process.
    [UnmanagedCallersOnly]
    private static void Retain(nint userData, ulong target)
    {
        From(userData).Objects.Retain(target);
    }

    [UnmanagedCallersOnly]
    private static void Release(nint userData, ulong target)
    {
        HostCallbacks host = From(userData);
        try
        {
            host.Objects.Release(target);
        }
        catch (Exception exception)
        {
            host._application.Fail(exception);
        }
    }

    [UnmanagedCallersOnly]
    private static void ErrorMessage(nint userData, NativeStringView* message)
    {
        HostCallbacks host = From(userData);
        *message = host._values.Text(host._error);
    }

    [UnmanagedCallersOnly]
    private static byte LoadResource(
        nint userData,
        NativeStringView uri,
        NativeStringView* bytes,
        byte* found)
    {
        HostCallbacks host = From(userData);
        try
        {
            string path = ResourceAddress.PathOf(ValueMarshaller.Decode(uri));
            if (!host._application.Resources.TryLoad(path, out ReadOnlyMemory<byte> content))
            {
                *found = 0;
                return Success;
            }

            *bytes = host._values.Pin(content);
            *found = 1;
            return Success;
        }
        catch (Exception exception)
        {
            return host.Fail(exception, Diagnostics.DiagnosticCode.ResourceFailed, resource: ValueMarshaller.Decode(uri));
        }
    }

    [UnmanagedCallersOnly]
    private static void DispatchPosted(nint userData)
    {
        HostCallbacks host = From(userData);
        try
        {
            host._application.Dispatcher.RunPending();
        }
        catch (Exception exception)
        {
            host._application.Fail(exception);
        }
    }

    [UnmanagedCallersOnly]
    private static void WindowEvent(
        nint userData,
        ulong window,
        uint kind,
        NativeStringView detail,
        double width,
        double height,
        uint state,
        ulong ticket)
    {
        HostCallbacks host = From(userData);
        try
        {
            host._application.OnWindowEvent(window, kind, ValueMarshaller.Decode(detail), new Size(width, height), (Windowing.WindowState)state, ticket);
        }
        catch (Exception exception)
        {
            host._application.Fail(exception);
        }
    }

    [UnmanagedCallersOnly]
    private static void Report(nint userData, NativeDiagnostic* problem)
    {
        HostCallbacks host = From(userData);
        try
        {
            static string? Optional(NativeStringView view) => view.Length == 0 ? null : ValueMarshaller.Decode(view);
            host._application.Report(new Diagnostics.DomleafDiagnostic(problem->Code, problem->Severity,
                ValueMarshaller.Decode(problem->Message), problem->WindowId == 0 ? null : problem->WindowId,
                Optional(problem->ResourceUri), Optional(problem->ComponentUri), Optional(problem->BindingExpression),
                Optional(problem->PropertyPath), problem->OperationId == 0 ? null : problem->OperationId,
                problem->HasNativeError == 0 ? null : problem->NativeErrorCode));
        }
        catch (Exception exception)
        {
            host._application.Fail(exception);
        }
    }

    private byte Fail(
        Exception exception,
        Diagnostics.DiagnosticCode code = Diagnostics.DiagnosticCode.InternalFailure,
        string? property = null,
        string? resource = null)
    {
        string message = exception.GetType().Name;
        try
        {
            message = exception.Message ?? message;
            _application.Report(new Diagnostics.DomleafDiagnostic(code, Diagnostics.DiagnosticSeverity.Error,
                message, ResourceUri: resource, PropertyPath: property, OriginalException: exception));
        }
        catch (Exception diagnosticHandlerError)
        {
            _application.Fail(diagnosticHandlerError);
        }
        _error = message;
        return Failure;
    }

    private object Command(ulong id)
    {
        object command = Objects.Get(id);
        return command is ICommand or Action or Action<object?> or Action<DomEvent>
            ? command
            : throw new InvalidOperationException($"'{command.GetType()}' is not a supported action. Expected ICommand, Action, Action<object?> or Action<DomEvent>.");
    }
}