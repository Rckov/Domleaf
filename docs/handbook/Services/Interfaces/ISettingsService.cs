using Domleaf.Handbook.Models;

namespace Domleaf.Handbook.Services.Interfaces;

internal interface ISettingsService
{
    bool TryLoad(out HandbookSettings settings);
    bool TrySave(HandbookSettings settings);
}