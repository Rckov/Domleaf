using Domleaf;

namespace Taskmgr.Models.Tests;

[BindableModel]
internal sealed record TestNode(string Name, IReadOnlyList<TestNode> Children);