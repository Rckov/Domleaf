using System.Runtime.ExceptionServices;

namespace Domleaf.Tests;

public sealed class ApplicationTests
{
    // A process can create only one engine, so every assertion about its message loop lives in this test.
    [Fact]
    public void RunRethrowsTheFailureAndEndsTheDispatcherAndOpenWindows()
    {
        Exception? failure = null;
        Thread ui = new(() =>
        {
            try
            {
                RunFailingLoop();
            }
            catch (Exception exception)
            {
                failure = exception;
            }
        });
        ui.SetApartmentState(ApartmentState.STA);
        ui.Start();
        ui.Join();
        if (failure is not null)
        {
            ExceptionDispatchInfo.Throw(failure);
        }
    }

    private static void RunFailingLoop()
    {
        Pages pages = new();
        using Application application = new(pages);
        Window window = new("Main.html");
        int closed = 0;
        window.Closed += (_, _) => closed++;
        application.Show(window);
        Window other = new("Main.html");
        application.Show(other);
        window.Closed += (_, _) => throw new InvalidOperationException("Close failed.");
        int otherClosed = 0;
        other.Closed += (_, _) => otherClosed++;

        Exception? wrongThread = null;
        Thread disposer = new(() => wrongThread = Record.Exception(application.Dispose));
        disposer.Start();
        disposer.Join();
        Assert.IsType<InvalidOperationException>(wrongThread);
        Assert.True(window.IsOpen);

        InvalidOperationException expected = new("Posted work failed.");
        SynchronizationContext? context = null;
        application.Dispatcher.Post(() =>
        {
            context = SynchronizationContext.Current;
            Assert.Throws<InvalidOperationException>(application.Dispose);
            Assert.Throws<InvalidOperationException>(application.Run);
            throw expected;
        });

        Assert.Same(expected, Assert.Throws<InvalidOperationException>(application.Run));
        Assert.Contains("Theme.css", pages.Requests);
        Assert.DoesNotContain("Theme.css?v=2", pages.Requests);
        Assert.Equal(1, closed);
        Assert.Equal(1, otherClosed);
        Assert.False(window.IsOpen);
        Assert.False(other.IsOpen);
        Assert.False(application.Dispatcher.Post(() => { }));
        Assert.Throws<InvalidOperationException>(() => application.Show(new Window("Main.html")));

        Exception? sent = null;
        Thread sender = new(() => sent = Record.Exception(() => context!.Send(_ => { }, null)))
        {
            IsBackground = true,
        };
        sender.Start();
        Assert.True(sender.Join(TimeSpan.FromSeconds(10)));
        Assert.IsType<ObjectDisposedException>(sent);
    }

    private sealed class Pages : IResourceProvider
    {
        public List<string> Requests { get; } = [];

        public bool TryLoad(string path, out ReadOnlyMemory<byte> content)
        {
            Requests.Add(path);
            content = path == "Theme.css"
                ? "body { color: black; }"u8.ToArray()
                : "<!doctype html><html><head><link rel='stylesheet' href='Theme.css?v=2'></head><body></body></html>"u8.ToArray();
            return path is "Main.html" or "Theme.css";
        }
    }
}