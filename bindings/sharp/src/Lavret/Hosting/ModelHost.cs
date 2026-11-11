using System.Buffers;
using System.Collections;
using System.Globalization;
using System.Runtime.InteropServices;
using System.Text;
using System.Windows.Input;
using Lavret.Binding.Models;
using Lavret.Components;
using Lavret.Interop;
using Lavret.Resources;

namespace Lavret.Hosting;

/// <summary>
/// Answers the engine callbacks: model properties, commands, converters, components, resources
/// and the notifications of the message loop.
/// </summary>
/// <remarks>
/// Text and bytes handed to the engine stay valid until the next callback, as engine.h requires,
/// so one scratch buffer and one pinned resource serve every callback.
/// </remarks>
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
    private byte* _scratch;
    private int _scratchCapacity;
    private MemoryHandle _pinned;
    private string _error = string.Empty;

    public ModelHost(Application application, IResourceProvider resources, Dispatcher dispatcher)
    {
        _application = application;
        _resources = resources;
        Objects = new ObjectRegistry(dispatcher);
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
        DispatchPosted = &DispatchPosted,
        WindowClosed = &WindowClosed,
        DiagnosticsAvailable = &DiagnosticsAvailable,
    };

    public void Dispose()
    {
        _pinned.Dispose();
        NativeMemory.Free(_scratch);
        _scratch = null;
        _scratchCapacity = 0;
    }

    private static ModelHost From(nint userData)
    {
        ModelHost host = (ModelHost)GCHandle.FromIntPtr(userData).Target!;
        host._pinned.Dispose();
        host._pinned = default;
        return host;
    }

    [UnmanagedCallersOnly]
    private static byte GetProperty(nint userData, ulong target, NativeStringView name, NativeValue* result)
    {
        ModelHost host = From(userData);
        try
        {
            object model = host.Objects.Get(target);
            string property = Decode(name);
            if (!ModelAccessors.For(model).TryGet(property, out object? value))
            {
                throw new InvalidOperationException($"'{model.GetType()}' has no readable property '{property}'.");
            }

            *result = host.ToNative(value);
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
            string property = Decode(name);
            if (!ModelAccessors.For(model).TrySet(property, host.FromNative(value)))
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
            *result = host.Command(command).CanExecute(host.FromNative(parameter)) ? (byte)1 : (byte)0;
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
            host.Command(command).Execute(host.FromNative(parameter));
            return Success;
        }
        catch (Exception exception)
        {
            return host.Fail(exception);
        }
    }

    [UnmanagedCallersOnly]
    private static byte Convert(nint userData, NativeStringView converter, NativeValue* value, NativeValue* result)
    {
        ModelHost host = From(userData);
        try
        {
            string name = Decode(converter);
            if (!host._converters.TryGetValue(name, out Func<object?, object?>? convert))
            {
                throw new InvalidOperationException($"Value converter '{name}' is not registered.");
            }

            *result = host.ToNative(convert(host.FromNative(value)));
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
            *result = host.ToNative(list[checked((int)index)]);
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
            *result = host.Text(text);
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
            if (!host._components.TryGetValue(Decode(tag), out Func<ComponentContext, object>? factory))
            {
                *result = default;
                return Success;
            }

            Dictionary<string, string> values = new((int)attributesLength, StringComparer.OrdinalIgnoreCase);
            for (nuint index = 0; index < attributesLength; index++)
            {
                values[Decode(attributes[index].Name)] = Decode(attributes[index].Value);
            }

            *result = host.ToNative(factory(new ComponentContext(values)));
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
        *message = host.Text(host._error);
    }

    [UnmanagedCallersOnly]
    private static byte LoadResource(nint userData, NativeStringView uri, NativeStringView* bytes, byte* found)
    {
        ModelHost host = From(userData);
        try
        {
            string address = Decode(uri);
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

            host._pinned = content.Pin();
            *bytes = new NativeStringView { Data = (byte*)host._pinned.Pointer, Length = (nuint)content.Length };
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
    private static void DiagnosticsAvailable(nint userData)
    {
        ModelHost host = From(userData);
        try
        {
            host._application.ReportDiagnostics();
        }
        catch (Exception exception)
        {
            host._application.Fail(exception);
        }
    }

    private static string Decode(NativeStringView view) =>
        view.Data == null ? string.Empty : Encoding.UTF8.GetString(view.Data, checked((int)view.Length));

    private byte Fail(Exception exception)
    {
        _error = exception.Message;
        return Failure;
    }

    private ICommand Command(ulong id) => Objects.Get(id) as ICommand
        ?? throw new InvalidOperationException($"'{Objects.Get(id).GetType()}' is not a command.");

    /// <summary>
    /// Converts a value for the engine; an object value carries one new reference.
    /// </summary>
    private NativeValue ToNative(object? value) => value switch
    {
        null => default,
        bool boolean => new NativeValue { Kind = NativeValueKind.Bool, Boolean = boolean ? (byte)1 : (byte)0 },
        string text => new NativeValue { Kind = NativeValueKind.Text, Text = Text(text) },
        char character => new NativeValue { Kind = NativeValueKind.Text, Text = Text(character.ToString()) },
        sbyte or byte or short or ushort or int or uint or long =>
            new NativeValue { Kind = NativeValueKind.Int, Integer = System.Convert.ToInt64(value, CultureInfo.InvariantCulture) },
        ulong number => new NativeValue { Kind = NativeValueKind.Int, Integer = checked((long)number) },
        float or double or decimal =>
            new NativeValue { Kind = NativeValueKind.Float, Number = System.Convert.ToDouble(value, CultureInfo.InvariantCulture) },
        _ => new NativeValue { Kind = NativeValueKind.Object, Object = Objects.Add(value) },
    };

    /// <summary>
    /// Converts a value from the engine; integers that fit become <see cref="int"/>, as C# literals do.
    /// </summary>
    private object? FromNative(NativeValue* value) => value->Kind switch
    {
        NativeValueKind.Null => null,
        NativeValueKind.Bool => value->Boolean != 0,
        NativeValueKind.Int => value->Integer is >= int.MinValue and <= int.MaxValue
            ? (object)(int)value->Integer
            : value->Integer,
        NativeValueKind.Float => value->Number,
        NativeValueKind.Text => Decode(value->Text),
        NativeValueKind.Object => Objects.Get(value->Object),
        _ => throw new InvalidOperationException($"The engine passed an unknown value kind {value->Kind}."),
    };

    private NativeStringView Text(string text)
    {
        int length = Encoding.UTF8.GetByteCount(text);
        if (length > _scratchCapacity)
        {
            _scratch = (byte*)NativeMemory.Realloc(_scratch, (nuint)length);
            _scratchCapacity = length;
        }

        Encoding.UTF8.GetBytes(text, new Span<byte>(_scratch, length));
        return new NativeStringView { Data = _scratch, Length = (nuint)length };
    }
}