namespace Domleaf.Handbook.Models;

internal static class FilePath
{
    internal static string Normalize(string path)
    {
        string input = path.Trim().Replace('/', Path.DirectorySeparatorChar);
        if (!Path.IsPathFullyQualified(input) || input.StartsWith(@"\\?\", StringComparison.Ordinal)
            || input.StartsWith(@"\\.\", StringComparison.Ordinal))
        {
            throw new FileProblem("FileErrorPath");
        }

        return Path.TrimEndingDirectorySeparator(Path.GetFullPath(input));
    }

    internal static bool Contains(string root, string directory)
    {
        string relative = Path.GetRelativePath(root, directory);
        return relative != ".." && !relative.StartsWith(@"..\", StringComparison.Ordinal) && !Path.IsPathRooted(relative);
    }
}