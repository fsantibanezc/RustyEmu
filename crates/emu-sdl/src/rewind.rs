use std::collections::VecDeque;

pub struct RewindBuffer {
    snapshots: VecDeque<Vec<u8>>,
    max_snapshots: usize,
    capture_interval: u32,
}

impl RewindBuffer {
    pub fn new(max_snapshots: usize, capture_interval: u32) -> Self {
        Self {
            snapshots: VecDeque::with_capacity(max_snapshots),
            max_snapshots: max_snapshots.max(1),
            capture_interval: capture_interval.max(1),
        }
    }

    pub fn should_capture(&self, frame_counter: u32) -> bool {
        frame_counter % self.capture_interval == 0
    }

    pub fn push(&mut self, state: Vec<u8>) {
        if self.snapshots.len() >= self.max_snapshots {
            self.snapshots.pop_front();
        }
        self.snapshots.push_back(state);
    }

    pub fn pop(&mut self) -> Option<Vec<u8>> {
        self.snapshots.pop_back()
    }

    pub fn is_empty(&self) -> bool {
        self.snapshots.is_empty()
    }

    pub fn len(&self) -> usize {
        self.snapshots.len()
    }

    pub fn clear(&mut self) {
        self.snapshots.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_buffer_evicts_oldest_and_pops_newest() {
        let mut rb = RewindBuffer::new(3, 10);
        rb.push(vec![1]);
        rb.push(vec![2]);
        rb.push(vec![3]);
        rb.push(vec![4]);
        assert_eq!(rb.len(), 3);
        assert_eq!(rb.pop(), Some(vec![4]));
        assert_eq!(rb.pop(), Some(vec![3]));
        assert_eq!(rb.pop(), Some(vec![2]));
        assert_eq!(rb.pop(), None);
        assert!(rb.is_empty());
    }
}
