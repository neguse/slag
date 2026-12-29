/// Why a computation ended without an answer.
///
/// None of these is a mistake in the shader.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stop {
    /// A source is missing. The host has to provide it.
    NeedSource,
    /// The work allowed for one call is used up. The next call goes on from there.
    Paused,
    /// The work or the size allowed for the request is used up.
    Limit,
    /// A question has to be answered before the ones that led to it can go on, because they are nested too deeply for the stack or use what the answer changes. Then they start again.
    Deep,
    /// The size of a type depends on itself. So many of the sizes that are being counted are a part of that, and each of them takes another answer.
    Circle(usize),
}

/// Who has tables with data of a session. Each counts its own.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Holder {
    /// The files that the host has given.
    Store,
    /// Names, and the sources that are read, with those that macros make.
    Sources,
    /// A file that is being read or parsed.
    File,
    /// The files that have been read, as long as they belong to no module.
    Files,
    /// What is known about the declarations.
    World,
    /// The code of functions, as it is for all their arguments.
    Bodies,
    /// The derivatives of functions, as they are for all arguments.
    Derivatives,
    /// The program that is being put together.
    Program,
    /// The programs that are complete, and what was made of them.
    Outputs,
}

const HOLDERS: usize = Holder::Outputs as usize + 1;

/// How many bytes one unit of work can add at most.
const BYTES_PER_WORK: u64 = 256;
/// The part of the held bytes for which counting them again is worth the time.
const LOOKS: u64 = 1024;

/// Counts work instead of time, so that a limit has the same effect on every machine.
///
/// It also adds up what is held, because a program can fill the memory long before it takes much time.
#[derive(Clone, Debug)]
pub struct Meter {
    used: u64,
    call_start: u64,
    call_end: u64,
    request_end: u64,
    /// How many bytes all holders may have together.
    most: u64,
    /// How many each had when it counted them the last time.
    held: [u64; HOLDERS],
    /// The work after which somebody has to count again.
    look_at: u64,
    /// There was more than is allowed. This stays so until the next call begins, because whoever finds it out cannot always stop at once.
    is_over: bool,
}

impl Meter {
    pub fn unlimited() -> Self {
        Meter {
            used: 0,
            call_start: 0,
            call_end: u64::MAX,
            request_end: u64::MAX,
            most: u64::MAX,
            held: [0; HOLDERS],
            look_at: u64::MAX,
            is_over: false,
        }
    }
    /// Starts a call. The work of earlier calls for the same request stays counted.
    pub fn begin_call(&mut self, per_call: Option<u64>) {
        self.call_start = self.used;
        self.call_end = per_call.map_or(u64::MAX, |n| self.used.saturating_add(n));
    }
    /// The work since the call has started.
    pub fn used_in_call(&self) -> u64 {
        self.used - self.call_start
    }
    pub fn begin_request(&mut self, per_request: Option<u64>) {
        self.used = 0;
        self.call_start = 0;
        self.request_end = per_request.unwrap_or(u64::MAX);
    }
    /// Sets how many bytes may be held. Everybody has to count at once.
    pub fn allow(&mut self, bytes: Option<u64>) {
        self.most = bytes.unwrap_or(u64::MAX);
        self.is_over = false;
        self.look_at = match bytes {
            Some(_) => self.used,
            None => u64::MAX,
        };
    }
    /// Whether there is a limit for what is held.
    pub fn has_size(&self) -> bool {
        self.most != u64::MAX
    }
    /// Whether enough was done since the last count that the next one matters. Never without a limit.
    #[inline]
    pub fn is_due(&self) -> bool {
        self.used >= self.look_at
    }
    /// Takes the bytes that these have now. When all have too many together, the next cut ends the work.
    pub fn hold(&mut self, now: &[(Holder, usize)]) {
        for &(who, bytes) in now {
            self.held[who as usize] = bytes as u64;
        }
        let left = self.left();
        self.is_over |= left == 0;
        let all = self.most - left;
        self.look_at = self
            .used
            .saturating_add((left / BYTES_PER_WORK).max(all / LOOKS));
    }
    /// How many bytes may still be added.
    pub fn left(&self) -> u64 {
        self.most.saturating_sub(self.held.iter().sum())
    }
    /// Says that there was no room for what somebody wanted to add.
    pub fn overflow(&mut self) {
        self.is_over = true;
    }
    pub fn is_over(&self) -> bool {
        self.is_over
    }
    #[inline]
    pub fn work(&mut self, units: usize) {
        self.used = self.used.saturating_add(units as u64);
    }
    pub fn used(&self) -> u64 {
        self.used
    }
    /// Called between two steps of the work, so that every call makes progress.
    ///
    /// Only whoever knows which step comes next may do that. Anywhere else the next call would begin a step again, with what the first try has left behind.
    pub fn cut(&self) -> Result<(), Stop> {
        if self.used >= self.request_end || self.is_over {
            Err(Stop::Limit)
        } else if self.used >= self.call_end {
            Err(Stop::Paused)
        } else {
            Ok(())
        }
    }
    /// Called inside of a step.
    #[inline]
    pub fn check(&self) -> Result<(), Stop> {
        if self.used >= self.request_end || self.is_over {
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
