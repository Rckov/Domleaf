using System.ComponentModel;
using Domleaf.Binding;

namespace Domleaf.Tests;

public sealed class ObjectRegistryTests
{
    [Fact]
    public void AnObjectStaysRegisteredAndObservedUntilItsLastReferenceIsReleased()
    {
        ObjectRegistry objects = new(new Dispatcher());
        Observable model = new();

        ulong id = objects.Add(model);
        Assert.Equal(id, objects.Add(model));
        objects.Retain(id);
        objects.Release(id);
        objects.Release(id);
        Assert.Same(model, objects.Get(id));
        Assert.True(model.IsObserved);

        objects.Release(id);
        Assert.Throws<InvalidOperationException>(() => objects.Get(id));
        Assert.False(model.IsObserved);
    }

    private sealed class Observable : INotifyPropertyChanged
    {
        public event PropertyChangedEventHandler? PropertyChanged;

        public bool IsObserved => PropertyChanged is not null;
    }
}