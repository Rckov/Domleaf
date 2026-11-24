#pragma once

// C++ objects cross the DLL boundary. The host and its clients must use matching
// dynamic MSVC runtimes and STL iterator debug levels.
#ifndef _DLL
#error "Domleaf requires the dynamic MSVC runtime (/MD or /MDd)."
#endif

#ifdef DOMLEAF_HOST_EXPORTS
#define DOMLEAF_HOST_API __declspec(dllexport)
#else
#define DOMLEAF_HOST_API __declspec(dllimport)
#endif
