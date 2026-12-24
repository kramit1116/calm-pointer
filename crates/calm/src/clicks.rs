//! Presses and releases. Whatever is swallowed is swallowed in pairs, and no press or release is ever invented.

/// A mouse button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Left,
    Right,
    Middle,
    Back,
    Forward,
}

impl Button {
    pub const ALL: [Self; 5] = [Self::Left, Self::Right, Self::Middle, Self::Back, Self::Forward];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum State {
    #[default]
    Up,
    /// Down, and the system knows.
    Down,
    /// Down, and the system was not told.
    Hidden,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Clicks {
    state: [State; 5],
    released: [Option<u64>; 5],
}

impl Clicks {
    /// Whether the press is to be passed on. `bounce_ms` of 0 passes everything.
    pub fn press(&mut self, button: Button, now: u64, bounce_ms: u64) -> bool {
        let i = button as usize;
        let bounce = self.released[i].is_some_and(|at| now.saturating_sub(at) < bounce_ms);
        // A second press without a release means a release was lost on the way; the system knows of the first.
        let known = self.state[i] == State::Down;
        self.state[i] = if bounce && !known { State::Hidden } else { State::Down };
        self.state[i] == State::Down
    }

    /// Whether the release is to be passed on.
    pub fn release(&mut self, button: Button, now: u64) -> bool {
        let i = button as usize;
        let was = std::mem::take(&mut self.state[i]);
        self.released[i] = Some(now);
        was != State::Hidden
    }

    /// Whether the system believes some button is down.
    pub fn any_down(&self) -> bool {
        self.state.contains(&State::Down)
    }
}
