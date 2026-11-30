#pragma once

/// @file export.hpp
/// The host and its clients must use matching
/// dynamic MSVC runtimes and STL iterator debug levels.
#ifndef _DLL
#error "Domleaf requires the dynamic MSVC runtime (/MD or /MDd)."
#endif

#ifdef DOMLEAF_HOST_EXPORTS
/// Marks a declaration for import or export across the host DLL boundary.
#define DOMLEAF_HOST_API __declspec(dllexport)
#else
/// Marks a declaration for import or export across the host DLL boundary.
#define DOMLEAF_HOST_API __declspec(dllimport)
#endif
