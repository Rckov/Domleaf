namespace Domleaf.Handbook.Models;

internal record FileInfoSnapshot(string Path, string Name, bool Directory, bool Link, long? Bytes, DateTime ModifiedUtc, DateTime CreatedUtc);