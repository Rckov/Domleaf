using System.ComponentModel;
using System.Globalization;
using Lavret.Binding.Models;

namespace Taskmgr.Abstractions;

internal interface ILocalizer : IModelAccessor, INotifyPropertyChanged
{
    CultureInfo Culture { get; }

    void Load(string code);

    string Get(string key);

    string Format(string key, params object[] arguments);

    string Describe(Exception exception);
}