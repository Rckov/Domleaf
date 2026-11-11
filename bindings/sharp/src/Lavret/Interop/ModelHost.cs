using System.Collections;
using System.Globalization;
using System.Runtime.InteropServices;
using System.Windows.Input;
using Lavret.Binding;

namespace Lavret.Interop;

/// <summary>
/// Answers the callbacks of the engine from the application objects.
/// </summary>
internal sealed unsafe class ModelHost : IDisposable
{
    private const byte Success = 1;
    private const byte Failure = 0;
    private const string ResourceScheme = "memory:";

    private readonly Application _application;
    private readonly IResourceProvider _resources;
    private readonly Dictionary<string, Func<object?, object?>> _converters = new(StringComparer.Ordinal);
    private readonly Dictionary<string, Func<ComponentContext, object>> _components =
        new(StringComparer.OrdinalIgnoreCase);
    private readonly ValueMarshaller _values;
    private string _error = string.Empty;

    public ModelHost(Application application, IResourceProvider resources, Dispatcher dispatcher)
    {
        _application = application;
        _resources = resources;
        Objects = new ObjectRegistry(dispatcher);
        _values = new ValueMarshaller(Objects);
    }

    public ObjectRegistry Objects { get; }

    public void AddConverter(string name, Func<object?, object?> converter) => _converters[name] = converter;

    public void AddComponent(string tag, Func<ComponentContext, object> factory) => _components[tag] = factory;

    public NativeHostCallbacks CreateCallbacks(nint userData) => new()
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
        WindowClosed = &WindowClosed,
    };

    public void Dispose() => _values.Dispose();

    private static ModelHost From(nint userData)
    {
        ModelHost host = (ModelHost)GCHandle.FromIntPtr(userData).Target!;
        host._values.BeginCallback();
        return host;
    }

    [UnmanagedCallersOnly]
    private static byte GetProperty(nint userData, ulong target, NativeStringView name, NativeValue* result)
    {
        ModelHost host = From(userData);
        try
        {
            object model = host.Objects.Get(target);
            string property = ValueMarshaller.Decode(name);
            if (!ModelAccessors.For(model).TryGet(property, out object? value))
            {
                throw new InvalidOperationException($"'{model.GetType()}' has no readable property '{property}'.");
            }

            *result = host._values.ToNative(value);
            return Success;
        }
        catch (Exception exception)
        {
            return host.Fail(exception);
        }
    }

    [UnmanagedCallersOnly]
    private static byte SetProperty(nint userData, ulong target, NativeStringView name, NativeValue* value)
    {
        ModelHost host = From(userData);
        try
        {
            object model = host.Objects.Get(target);
            string property = ValueMarshaller.Decode(name);
            if (!ModelAccessors.For(model).TrySet(property, host._values.FromNative(value)))
            {
                throw new InvalidOperationException(
                    $"'{model.GetType()}' has no writable property '{property}' that accepts the value.");
            }

            return Success;
        }
        catch (Exception exception)
        {
            return host.Fail(exception);
        }
    }

    [UnmanagedCallersOnly]
    private static byte CanExecute(nint userData, ulong command, NativeValue* parameter, byte* result)
    {
        ModelHost host = From(userData);
        try
        {
            *result = host.Command(command).CanExecute(host._values.FromNative(parameter)) ? (byte)1 : (byte)0;
            return Success;
        }
        catch (Exception exception)
        {
            return host.Fail(exception);
        }
    }

    [UnmanagedCallersOnly]
    private static byte Execute(nint userData, ulong command, NativeValue* parameter)
    {
        ModelHost host = From(userData);
        try
        {
            host.Command(command).Execute(host._values.FromNative(parameter));
        }
        catch (Exception exception)
        {
            host._application.Fail(exception);
        }

        return Success;
    }

    [UnmanagedCallersOnly]
    private static byte Convert(nint userData, NativeStringView converter, NativeValue* value, NativeValue* result)
    {
        ModelHost host = From(userData);
        try
        {
            string name = ValueMarshaller.Decode(converter);
            if (!host._converters.TryGetValue(name, out Func<object?, object?>? convert))
            {
                throw new InvalidOperationException($"Value converter '{name}' is not registered.");
            }

            *result = host._values.ToNative(convert(host._values.FromNative(value)));
            return Success;
        }
        catch (Exception exception)
        {
            return host.Fail(exception);
        }
    }

    [UnmanagedCallersOnly]
    private static byte ListLength(nint userData, ulong target, long* result)
    {
        ModelHost host = From(userData);
        try
        {
            *result = host.Objects.Get(target) is IList list ? list.Count : -1;
            return Success;
        }
        catch (Exception exception)
        {
            return host.Fail(exception);
        }
    }

    [UnmanagedCallersOnly]
    private static byte ListItem(nint userData, ulong target, ulong index, NativeValue* result)
    {
        ModelHost host = From(userData);
        try
        {
            IList list = (IList)host.Objects.Get(target);
            *result = host._values.ToNative(list[checked((int)index)]);
            return Success;
        }
        catch (Exception exception)
        {
            return host.Fail(exception);
        }
    }

    [UnmanagedCallersOnly]
    private static byte Display(nint userData, ulong target, NativeStringView* result)
    {
        ModelHost host = From(userData);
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
            return host.Fail(exception);
        }
    }

    [UnmanagedCallersOnly]
    private static byte AreEqual(nint userData, ulong left, ulong right, byte* result)
    {
        ModelHost host = From(userData);
        try
        {
            *result = Equals(host.Objects.Get(left), host.Objects.Get(right)) ? (byte)1 : (byte)0;
            return Success;
        }
        catch (Exception exception)
        {
            return host.Fail(exception);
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
        ModelHost host = From(userData);
        try
        {
            if (!host._components.TryGetValue(ValueMarshaller.Decode(tag), out Func<ComponentContext, object>? factory))
            {
                *result = default;
                return Success;
            }

            Dictionary<string, string> values = new((int)attributesLength, StringComparer.OrdinalIgnoreCase);
            for (nuint index = 0; index < attributesLength; index++)
            {
                values[ValueMarshaller.Decode(attributes[index].Name)] = ValueMarshaller.Decode(attributes[index].Value);
            }

            *result = host._values.ToNative(factory(new ComponentContext(values)));
            return Success;
        }
        catch (Exception exception)
        {
            return host.Fail(exception);
        }
    }

    // An unknown id breaks the reference contract; the exception ends the process.
    [UnmanagedCallersOnly]
    private static void Retain(nint userData, ulong target) => From(userData).Objects.Retain(target);

    [UnmanagedCallersOnly]
    private static void Release(nint userData, ulong target) => From(userData).Objects.Release(target);

    [UnmanagedCallersOnly]
    private static void ErrorMessage(nint userData, NativeStringView* message)
    {
        ModelHost host = From(userData);
        *message = host._values.Text(host._error);
    }

    [UnmanagedCallersOnly]
    private static byte LoadResource(nint userData, NativeStringView uri, NativeStringView* bytes, byte* found)
    {
        ModelHost host = From(userData);
        try
        {
            string address = ValueMarshaller.Decode(uri);
            if (!address.StartsWith(ResourceScheme, StringComparison.Ordinal))
            {
                throw new InvalidOperationException($"Resource '{address}' is not a memory: URI.");
            }

            string path = Uri.UnescapeDataString(address[ResourceScheme.Length..].TrimStart('/'));
            if (!host._resources.TryLoad(path, out ReadOnlyMemory<byte> content))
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
            return host.Fail(exception);
        }
    }

    [UnmanagedCallersOnly]
    private static void DispatchPosted(nint userData)
    {
        ModelHost host = From(userData);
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
    private static void WindowClosed(nint userData, ulong window)
    {
        ModelHost host = From(userData);
        try
        {
            host._application.OnWindowClosed(window);
        }
        catch (Exception exception)
        {
            host._application.Fail(exception);
        }
    }

    [UnmanagedCallersOnly]
    private static void Report(nint userData, NativeStringView problem)
    {
        ModelHost host = From(userData);
        try
        {
            host._application.Report(ValueMarshaller.Decode(problem));
        }
        catch (Exception exception)
        {
            host._application.Fail(exception);
        }
    }

    private byte Fail(Exception exception)
    {
        _error = exception.Message;
        return Failure;
    }

    private ICommand Command(ulong id) => Objects.Get(id) as ICommand
        ?? throw new InvalidOperationException($"'{Objects.Get(id).GetType()}' is not a command.");
}