using Domleaf.Handbook.Models;

namespace Domleaf.Handbook.Services.Interfaces;

internal interface ITopicSourceService
{
    TopicSources Load(Topic topic);
}