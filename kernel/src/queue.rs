pub struct ArrayQueue<T, const N: usize> {
    pos: usize,
    pub data: [Option<T>; N],
}

impl<T: Copy, const N: usize> ArrayQueue<T, N> {
    pub const fn new() -> Self {
        Self {
            pos: 0,
            data: [None; _],
        }
    }

    pub fn push(&mut self, value: T) {
        if self.pos > self.capacity() - 1 {
            self.data.rotate_left(1);
            if let Some(last) = self.data.last_mut() {
                *last = Some(value);
            }
            return;
        }
        if let Some(v) = self.data.get_mut(self.pos) {
            *v = Some(value);
        }
        self.pos += 1;
    }

    pub fn pop(&mut self) -> Option<T> {
        let ret = self.data.first_mut()?.take();
        self.data.rotate_left(1);
        self.pos -= 1;
        ret
    }

    pub const fn count(&self) -> usize {
        self.pos
    }

    pub const fn capacity(&self) -> usize {
        self.data.len()
    }
}
