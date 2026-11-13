#pragma once

#include "system.hpp"

namespace taskmgr {

std::vector<Service> read_services();
std::vector<Session> read_sessions();
std::map<DWORD, Owner> read_owners(std::map<std::wstring, std::string>& accounts);

}