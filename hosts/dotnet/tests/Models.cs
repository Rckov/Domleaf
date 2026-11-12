namespace Domleaf.Tests.Models
{
    public enum OrderState
    {
        Pending,
        Running,
    }

    public class Entity
    {
        public string Name { get; set; } = string.Empty;
    }

    [BindableModel]
    public sealed class Order : Entity
    {
        public static int Shared { get; set; }

        public string Id { get; init; } = string.Empty;

        public int Count { get; set; }

        public double Price { get; set; }

        public int? Limit { get; set; }

        public OrderState State { get; set; }

        public int this[int index] => index;
    }
}

namespace Domleaf.Tests.Models.Archive
{
    [BindableModel]
    public sealed class Order
    {
        public string Note { get; set; } = string.Empty;
    }
}