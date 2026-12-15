#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target<T> {
    Button(T),
    Toggle(T),
    Background(T),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HitSelection {
    Unique,
    Frontmost,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hit<T> {
    pub target: Target<T>,
    pub enabled: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Context {
    pub scene_instance: u64,
    pub layout_revision: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Press<T> {
    pub pointer: i32,
    pub target: Target<T>,
    pub context: Context,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Release<T> {
    pub press: Press<T>,
    pub activate: bool,
}

#[derive(Debug)]
pub struct Input<T> {
    press: Option<Press<T>>,
}

impl<T> Default for Input<T> {
    fn default() -> Self {
        Self { press: None }
    }
}

impl<T: Copy> Input<T> {
    pub fn available(&self, busy: bool, button: i16) -> bool {
        self.press.is_none() && !busy && button == 0
    }

    pub fn press(
        &mut self,
        context: Context,
        pointer: i32,
        hits: &[Hit<T>],
        background: Option<T>,
        selection: HitSelection,
    ) -> Option<Press<T>> {
        if self.press.is_some() {
            return None;
        }
        // Hits are supplied in back-to-front drawing order.
        let mut enabled = hits.iter().rev().filter(|hit| hit.enabled);
        let target = match enabled.next() {
            Some(hit) if selection == HitSelection::Frontmost || enabled.next().is_none() => {
                hit.target
            }
            None if hits.is_empty() => Target::Background(background?),
            _ => return None,
        };
        let press = Press {
            pointer,
            target,
            context,
        };
        self.press = Some(press);
        Some(press)
    }

    pub fn owner(&self, pointer: i32) -> Option<Press<T>> {
        self.press.filter(|press| press.pointer == pointer)
    }

    pub fn move_pointer(
        &mut self,
        pointer: i32,
        context: Context,
        stayed_inside: bool,
    ) -> Option<Press<T>> {
        let press = self.owner(pointer)?;
        if press.context != context || !stayed_inside {
            return self.cancel();
        }
        None
    }

    pub fn release(
        &mut self,
        pointer: i32,
        context: Context,
        busy: bool,
        stayed_inside: bool,
    ) -> Option<Release<T>> {
        let press = self.owner(pointer)?;
        self.press = None;
        Some(Release {
            press,
            activate: !busy && stayed_inside && press.context == context,
        })
    }

    pub fn cancel(&mut self) -> Option<Press<T>> {
        self.press.take()
    }
}
