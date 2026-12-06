use crate::Result;

pub struct ArrayQueue<T, const N: usize> {
    data: [Option<T>; N],
}

impl<T: Copy, const N: usize> ArrayQueue<T, N> {
    pub fn new() -> Self {
        Self { data: [None; _] }
    }

    pub fn push(&mut self, value: T) {
        self.data.rotate_left(1);
        if let Some(last) = self.data.last_mut() {
            *last = Some(value);
        }
    }

    pub fn pop(&mut self) -> Option<T> {
        let pos = self.data.iter().position(|v| v.is_some())?;
        self.data.get_mut(pos)?.take()
    }

    pub fn count(&self) -> usize {
        self.data.iter().filter(|v| v.is_some()).count()
    }

    pub fn capacity(&self) -> usize {
        self.data.len()
    }
}
