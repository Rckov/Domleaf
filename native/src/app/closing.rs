use super::App;

pub(super) struct Attempt {
    members: Vec<u64>,
    next: usize,
    waiters: Vec<u64>,
    exit: bool,
}

impl App {
    fn collect_subtree(&self, id: u64, members: &mut Vec<u64>) {
        members.push(id);
        let mut children: Vec<_> = self.windows.values().filter(|window| window.owner == id)
            .map(|window| window.id).collect();
        children.sort_unstable_by(|a, b| b.cmp(a));
        for child in children { self.collect_subtree(child, members); }
    }

    pub(super) fn begin_close(&mut self, id: u64, operation: Option<u64>) {
        if let Some(attempt) = self.attempt.as_mut().or(self.commit_after_picker.as_mut()) {
            if attempt.members.contains(&id) {
                attempt.waiters.extend(operation);
                return;
            }
        }
        self.waiting_close.push_back((id, operation));
        self.next_close();
    }

    fn finish_decision(&self, operation: u64, allowed: bool) {
        let result = u8::from(allowed);
        self.shared.finish_operation(operation, Ok(std::ptr::from_ref(&result).cast()));
    }

    pub(super) fn next_close(&mut self) {
        while self.attempt.is_none() && self.commit_after_picker.is_none() && !self.shared.stopping() {
            let (id, waiter, exit) = if let Some((id, operation)) = self.waiting_close.pop_front() {
                (id, operation, false)
            } else if !self.exit_waiters.is_empty() {
                if let Some(id) = self.windows.values().filter(|window| window.owner == 0).map(|window| window.id).max() {
                    (id, None, true)
                } else {
                    for waiter in std::mem::take(&mut self.exit_waiters) { self.finish_decision(waiter, true); }
                    return;
                }
            } else { return };
            if !self.windows.values().any(|window| window.id == id) {
                if let Some(waiter) = waiter { self.finish_decision(waiter, true); }
                continue;
            }
            let mut members = Vec::new();
            self.collect_subtree(id, &mut members);
            self.shared.set_close_pending(&members, true);
            for &member in &members { self.window_event_notification(member, 5, ""); }
            self.attempt = Some(Attempt { members, next: 0, waiters: waiter.into_iter().collect(), exit });
            self.ask(id);
        }
    }

    fn ask(&mut self, window: u64) {
        self.ticket = self.ticket.checked_add(1).expect("Close decision tickets exhausted");
        self.window_event_notification(window, 6, "");
    }

    pub(super) fn vote(&mut self, id: u64, ticket: u64, allow: bool) {
        let Some(attempt) = &mut self.attempt else { return };
        if ticket != self.ticket || attempt.members[attempt.next] != id { return; }
        attempt.next += 1;
        if allow && attempt.next < attempt.members.len() {
            let next = attempt.members[attempt.next];
            self.ask(next);
            return;
        }
        let attempt = self.attempt.take().unwrap();
        if allow && self.pickers.values().any(|picker| attempt.members.contains(&picker.owner)) {
            for &member in &attempt.members {
                self.dismiss_owner_messages(member);
                self.shared.close_owner(member);
            }
            self.commit_after_picker = Some(attempt);
            return;
        }
        self.end_attempt(attempt, allow);
    }

    pub(super) fn resume_commit(&mut self) {
        let Some(attempt) = &self.commit_after_picker else { return; };
        if self.shared.stopping() || self.pickers.values().any(|picker| attempt.members.contains(&picker.owner)) { return; }
        let attempt = self.commit_after_picker.take().unwrap();
        self.end_attempt(attempt, true);
    }

    fn end_attempt(&mut self, attempt: Attempt, allow: bool) {
        for id in self.shared.resolve_openings(&attempt.members, allow) { self.closed(id); }
        if allow {
            for &member in attempt.members.iter().rev() {
                let key = self.windows.iter().find_map(|(key, record)| (record.id == member).then_some(*key));
                if let Some(key) = key { self.close(key); }
            }
        } else {
            for &member in &attempt.members { self.window_event_notification(member, 7, ""); }
        }
        self.shared.set_close_pending(&attempt.members, false);
        for waiter in attempt.waiters { self.finish_decision(waiter, allow); }
        if attempt.exit && !allow {
            self.shared.end_exit();
            for waiter in std::mem::take(&mut self.exit_waiters) { self.finish_decision(waiter, false); }
        }
        self.next_close();
    }
}
