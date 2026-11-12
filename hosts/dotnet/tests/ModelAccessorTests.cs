using Domleaf.Binding;
using Domleaf.Tests.Models;

namespace Domleaf.Tests;

public sealed class ModelAccessorTests
{
    [Fact]
    public void WritesConvertPageTextToThePropertyType()
    {
        Order order = new() { Limit = 5 };
        IModelAccessor accessor = ModelAccessors.For(order);

        Assert.True(accessor.TrySet("Count", "42"));
        Assert.True(accessor.TrySet("Price", "1.5"));
        Assert.True(accessor.TrySet("State", "running"));
        Assert.True(accessor.TrySet("Limit", null));
        Assert.False(accessor.TrySet("Count", "many"));
        Assert.False(accessor.TrySet("Count", null));

        Assert.Equal(42, order.Count);
        Assert.Equal(1.5, order.Price);
        Assert.Equal(OrderState.Running, order.State);
        Assert.Null(order.Limit);
    }

    [Fact]
    public void AccessorsExposeOnlyThePublicInstanceProperties()
    {
        IModelAccessor accessor = ModelAccessors.For(new Order { Name = "first" });

        Assert.True(accessor.TryGet("Name", out object? name));
        Assert.Equal("first", name);
        Assert.False(accessor.TryGet("Shared", out _));
        Assert.False(accessor.TryGet("Item", out _));
        Assert.True(accessor.TryGet("Id", out _));
        Assert.False(accessor.TrySet("Id", "7"));
        Assert.True(ModelAccessors.For(new Models.Archive.Order()).TryGet("Note", out _));
    }
}