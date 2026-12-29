//! What a unit has to say of itself.

/// Which messages of a unit stand, and which of those the crew has read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Notices<M, const N: usize> {
    all: [M; N],
    /// For each of them whether it was read, if it stands.
    read: [Option<bool>; N],
}

impl<M: Copy, const N: usize> Notices<M, N> {
    /// `all` that there are, in the order in which they are read. None of them stands.
    pub const fn of(all: [M; N]) -> Self {
        Self {
            all,
            read: [None; N],
        }
    }

    /// Lets those stand that `stands` says. One that comes again has not been read.
    pub fn follow(&mut self, stands: impl Fn(M) -> bool) {
        for (read, message) in self.read.iter_mut().zip(self.all) {
            *read = stands(message).then(|| read.unwrap_or(false));
        }
    }

    /// Those that stand.
    pub fn standing(&self) -> impl Iterator<Item = M> {
        let all = self.all.into_iter().zip(self.read);
        all.filter_map(|(message, read)| read.map(|_| message))
    }

    /// Whether any stands.
    pub fn any(&self) -> bool {
        self.read.iter().any(Option::is_some)
    }

    /// Whether the crew has not read all that stand.
    pub fn has_unread(&self) -> bool {
        self.read.contains(&Some(false))
    }

    /// The crew has read the `nth` of those that stand.
    pub fn read(&mut self, nth: usize) {
        if let Some(read) = self.read.iter_mut().flatten().nth(nth) {
            *read = true;
        }
    }

    /// The crew has read all that stand.
    pub fn read_all(&mut self) {
        for read in self.read.iter_mut().flatten() {
            *read = true;
        }
    }
}
