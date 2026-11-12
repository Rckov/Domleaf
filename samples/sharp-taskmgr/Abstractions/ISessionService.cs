using Taskmgr.Models.Processes;
using Taskmgr.Models.Sessions;

namespace Taskmgr.Abstractions;

internal interface ISessionService
{
    IReadOnlyDictionary<int, ProcessOwner> ReadOwners();

    IReadOnlyList<SessionReading> Read();

    void Disconnect(int session);

    void Logoff(int session);
}