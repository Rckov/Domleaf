use super::{Dependency, DirtyQueue, HashMap, HashSet, Rc, Target, same_dependencies};
#[derive(Default)]
pub(super) struct DependencyIndex {
    index: HashMap<u64, HashMap<Rc<str>, HashSet<Target>>>,
    pub(super) scopes: HashMap<u64, HashSet<Target>>,
}
impl DependencyIndex {
    pub(super) fn invalidate(&self, dirty: &mut DirtyQueue, object: u64, property: Option<&str>) {
        let Some(properties) = self.index.get(&object) else {
            return;
        };
        match property {
            Some(property) => {
                if let Some(targets) = properties.get(property) {
                    dirty.extend(targets.iter().copied());
                }
            }
            None => {
                for targets in properties.values() {
                    dirty.extend(targets.iter().copied());
                }
            }
        }
    }

    pub(super) fn reindex(
        &mut self,
        target: Target,
        previous: &[Dependency],
        current: &[Dependency],
    ) {
        if !same_dependencies(previous, current) {
            self.unindex(target, previous);
            self.index(target, current);
        }
    }

    fn index(&mut self, target: Target, dependencies: &[Dependency]) {
        for dependency in dependencies {
            match dependency {
                Dependency::Property(object, property) => {
                    self.index
                        .entry(object.id())
                        .or_default()
                        .entry(Rc::clone(property))
                        .or_default()
                        .insert(target);
                }
                Dependency::Scope(scope) => {
                    self.scopes.entry(*scope).or_default().insert(target);
                }
            }
        }
    }

    pub(super) fn unindex(&mut self, target: Target, dependencies: &[Dependency]) {
        for dependency in dependencies {
            match dependency {
                Dependency::Property(object, property) => {
                    let Some(properties) = self.index.get_mut(&object.id()) else {
                        continue;
                    };
                    if let Some(targets) = properties.get_mut(property) {
                        targets.remove(&target);
                        if targets.is_empty() {
                            properties.remove(property);
                        }
                    }
                    if properties.is_empty() {
                        self.index.remove(&object.id());
                    }
                }
                Dependency::Scope(scope) => {
                    if let Some(targets) = self.scopes.get_mut(scope) {
                        targets.remove(&target);
                        if targets.is_empty() {
                            self.scopes.remove(scope);
                        }
                    }
                }
            }
        }
    }
}
