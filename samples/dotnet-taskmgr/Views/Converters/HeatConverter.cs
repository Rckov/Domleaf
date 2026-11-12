using System.Globalization;

namespace Taskmgr.Views.Converters;

internal class HeatConverter(params double[] steps)
{
    public object? Convert(object? value)
    {
        if (value is null)
        {
            return 0;
        }

        double number = System.Convert.ToDouble(value, CultureInfo.InvariantCulture);
        int level = 0;
        while (level < steps.Length && number >= steps[level])
        {
            level++;
        }

        return level;
    }
}