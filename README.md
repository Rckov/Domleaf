[![.NET](https://img.shields.io/badge/.NET-512BD4?logo=dotnet&logoColor=white)](hosts/dotnet) [![C++](https://img.shields.io/badge/C%2B%2B-00599C?logo=cplusplus&logoColor=white)](hosts/cpp) [![Python](https://img.shields.io/badge/Python-3776AB?logo=python&logoColor=white)](hosts/python) [![Java](https://img.shields.io/badge/Java-ED8B00?logo=openjdk&logoColor=white)](hosts/java) [![Release](https://github.com/Rckov/Domleaf/actions/workflows/release.yml/badge.svg)](https://github.com/Rckov/Domleaf/actions/workflows/release.yml)

![Domleaf](docs/assets/domleaf-header.png)

**Desktop interfaces with HTML and CSS, without a browser.**  
Your application defines the data each view can show and the actions a user can take. Domleaf connects the view to that data and those actions, so you can redesign the interface while keeping the logic behind it in place.

## Getting started

Download the Domleaf Handbook from [GitHub Releases](https://github.com/Rckov/Domleaf/releases). This interactive demo introduces the basics through working examples you can try and explore alongside their source code. Handbook languages: `ENG`, `CN`, `RU`

![Domleaf Handbook](docs/assets/handbook.png)

## Support

| Language | Windows x64 | Linux | macOS | Install |
| --- | :---: | :---: | :---: | --- |
| [C#](hosts/dotnet) | :white_check_mark: | :white_large_square: | :white_large_square: | ```dotnet add package Domleaf``` |
| [C++](hosts/cpp) | :white_check_mark: | :white_large_square: | :white_large_square: | ```vcpkg add port domleaf``` |
| [Python](hosts/python) | :white_check_mark: | :white_large_square: | :white_large_square: | ```python -m pip install domleaf``` |
| [Java](hosts/java) | :white_check_mark: | :white_large_square: | :white_large_square: | ```mvn dependency:get "-Dartifact=io.github.rckov:domleaf:0.4.5"``` |

Each supported language has its own SDK for the same Domleaf runtime. Select a language in the table to browse its SDK source.

[MIT license](LICENSE)
