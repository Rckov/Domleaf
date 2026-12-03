using Domleaf.Binding;

namespace Domleaf.Handbook.Models;

[BindableModel]
internal record Topic(string Key, string Title, string Description);

[BindableModel]
internal record ApiMember(string Name, string Contract);

[BindableModel]
internal record ApiGroup(string Name, string Sdk, ApiMember[] Members)
{
    public string Language
    {
        get
        {
            return Sdk switch
            {
                "cs" => "C#",
                "cpp" => "C++",
                "py" => "Python",
                "java" => "Java",
                _ => throw new InvalidOperationException(Sdk)
            };
        }
    }
}