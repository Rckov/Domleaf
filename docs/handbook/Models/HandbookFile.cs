using Domleaf.Binding;

namespace Domleaf.Handbook.Models;

[BindableModel]
internal record HandbookFile(string Name, params HandbookFile[] Children);