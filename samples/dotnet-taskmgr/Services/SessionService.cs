using System.ComponentModel;
using System.Runtime.InteropServices;
using System.Security.Principal;
using Taskmgr.Abstractions;
using Taskmgr.Models.Processes;
using Taskmgr.Models.Sessions;
using Taskmgr.Services.Native;

namespace Taskmgr.Services;

internal unsafe class SessionService : ISessionService
{
    private const int UserName = 5;
    private const int DomainName = 7;

    private readonly Dictionary<string, string> _accounts = new(StringComparer.Ordinal);

    public IReadOnlyDictionary<int, ProcessOwner> ReadOwners()
    {
        if (!NativeMethods.WTSEnumerateProcesses(
            0,
            0,
            1,
            out nint buffer,
            out int count))
        {
            throw new Win32Exception(Marshal.GetLastPInvokeError());
        }

        Dictionary<int, ProcessOwner> owners = new(count);
        try
        {
            WtsProcess* processes = (WtsProcess*)buffer;
            for (int index = 0; index < count; index++)
            {
                WtsProcess process = processes[index];
                if (process.UserSid != 0)
                {
                    owners[(int)process.Pid] = new ProcessOwner((int)process.SessionId, Resolve(new SecurityIdentifier(process.UserSid)));
                }
            }
        }
        finally
        {
            NativeMethods.WTSFreeMemory(buffer);
        }

        return owners;
    }

    public IReadOnlyList<SessionReading> Read()
    {
        if (!NativeMethods.WTSEnumerateSessions(
            0,
            0,
            1,
            out nint buffer,
            out int count))
        {
            throw new Win32Exception(Marshal.GetLastPInvokeError());
        }

        List<SessionReading> sessions = [];
        try
        {
            WtsSession* entries = (WtsSession*)buffer;
            for (int index = 0; index < count; index++)
            {
                WtsSession session = entries[index];
                string user = Query(session.Id, UserName);
                if (user.Length > 0)
                {
                    string domain = Query(session.Id, DomainName);
                    sessions.Add(new SessionReading(
                        session.Id,
                        domain.Length > 0 ? domain + "\\" + user : user,
                        Marshal.PtrToStringUni(session.Station)!,
                        (SessionState)session.State));
                }
            }
        }
        finally
        {
            NativeMethods.WTSFreeMemory(buffer);
        }

        return sessions;
    }

    public void Disconnect(int session)
    {
        if (!NativeMethods.WTSDisconnectSession(0, session, false))
        {
            throw new Win32Exception(Marshal.GetLastPInvokeError());
        }
    }

    public void Logoff(int session)
    {
        if (!NativeMethods.WTSLogoffSession(0, session, false))
        {
            throw new Win32Exception(Marshal.GetLastPInvokeError());
        }
    }

    private string Resolve(SecurityIdentifier sid)
    {
        if (_accounts.TryGetValue(sid.Value, out string? account))
        {
            return account;
        }

        try
        {
            account = sid.Translate(typeof(NTAccount)).Value;
        }
        catch (IdentityNotMappedException)
        {
            account = sid.Value;
        }

        _accounts[sid.Value] = account;
        return account;
    }

    private string Query(int session, int information)
    {
        if (!NativeMethods.WTSQuerySessionInformation(
            0,
            session,
            information,
            out nint buffer,
            out _))
        {
            throw new Win32Exception(Marshal.GetLastPInvokeError());
        }

        try
        {
            return Marshal.PtrToStringUni(buffer)!;
        }
        finally
        {
            NativeMethods.WTSFreeMemory(buffer);
        }
    }
}