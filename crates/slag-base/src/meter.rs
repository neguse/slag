/// Why a computation ended without an answer.
///
/// None of these is a mistake in the shader. The session keeps what it finished, and the next call goes on from there.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stop {
    /// A source is missing. The host has to provide it.
    NeedSource,
    /// The work allowed for one call is used up.
    Paused,
    /// The work or the size allowed for the request is used up.
    Limit,
    /// A question has to be answered before the ones that led to it can go on, because they are nested too deeply for the stack or use what the answer changes. Then they start again.
    Deep,
}

/// Counts work instead of time, so that a limit has the same effect on every machine.
#[derive(Clone, Debug)]
pub struct Meter {
    used: u64,
    call_end: u64,
    request_end: u64,
}

impl Meter {
    pub fn unlimited() -> Self {
        Meter {
            used: 0,
            call_end: u64::MAX,
            request_end: u64::MAX,
        }
    }
    /// Starts a call. The work of earlier calls for the same request stays counted.
    pub fn begin_call(&mut self, per_call: Option<u64>) {
        self.call_end = per_call.map_or(u64::MAX, |n| self.used.saturating_add(n));
    }
    pub fn begin_request(&mut self, per_request: Option<u64>) {
        self.used = 0;
        self.request_end = per_request.unwrap_or(u64::MAX);
    }
    #[inline]
    pub fn work(&mut self, units: usize) {
        self.used = self.used.saturating_add(units as u64);
    }
    pub fn used(&self) -> u64 {
        self.used
    }
    /// Called where the session has just stored an answer, so that every call makes progress.
    pub fn cut(&self) -> Result<(), Stop> {
        if self.used >= self.request_end {
            Err(Stop::Limit)
        } else if self.used >= self.call_end {
            Err(Stop::Paused)
        } else {
            Ok(())
        }
    }
    /// Called inside long loops. It does not pause, because nothing has been stored yet.
    #[inline]
    pub fn check(&self) -> Result<(), Stop> {
        if self.used >= self.request_end {
            Err(Stop::Limit)
        } else {
            Ok(())
        }
    }
}

impl Default for Meter {
    fn default() -> Self {
        Meter::unlimited()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pauses_only_at_cuts_and_stops_at_the_request_limit() {
        let mut m = Meter::unlimited();
        m.begin_request(Some(100));
        m.begin_call(Some(10));
        m.work(50);
        assert_eq!(m.check(), Ok(()));
        assert_eq!(m.cut(), Err(Stop::Paused));
        m.begin_call(Some(10));
        assert_eq!(m.cut(), Ok(()));
        m.work(60);
        assert_eq!(m.check(), Err(Stop::Limit));
    }
}
