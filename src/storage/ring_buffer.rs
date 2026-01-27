#![allow(dead_code)]

use std::collections::VecDeque;

/// Fixed-size ring buffer that evicts oldest items
#[derive(Debug)]
pub struct RingBuffer<T> {
    buffer: VecDeque<T>,
    capacity: usize,
}

impl<T> RingBuffer<T> {
    pub fn new(capacity: usize) -> Self {
        Self {
            buffer: VecDeque::with_capacity(capacity),
            capacity,
        }
    }

    pub fn push(&mut self, item: T) {
        if self.buffer.len() >= self.capacity {
            self.buffer.pop_front();
        }
        self.buffer.push_back(item);
    }

    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.buffer.iter()
    }

    pub fn len(&self) -> usize {
        self.buffer.len()
    }

    pub fn is_empty(&self) -> bool {
        self.buffer.is_empty()
    }

    /// Get items in reverse order (newest first)
    pub fn iter_rev(&self) -> impl Iterator<Item = &T> {
        self.buffer.iter().rev()
    }
}

impl<T: Clone> RingBuffer<T> {
    pub fn to_vec(&self) -> Vec<T> {
        self.buffer.iter().cloned().collect()
    }

    pub fn to_vec_rev(&self) -> Vec<T> {
        self.buffer.iter().rev().cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_push_within_capacity() {
        let mut buf: RingBuffer<i32> = RingBuffer::new(5);
        buf.push(1);
        buf.push(2);
        buf.push(3);

        assert_eq!(buf.len(), 3);
        assert_eq!(buf.to_vec(), vec![1, 2, 3]);
    }

    #[test]
    fn test_eviction_when_full() {
        let mut buf: RingBuffer<i32> = RingBuffer::new(3);
        buf.push(1);
        buf.push(2);
        buf.push(3);
        buf.push(4); // should evict 1

        assert_eq!(buf.len(), 3);
        assert_eq!(buf.to_vec(), vec![2, 3, 4]);
    }

    #[test]
    fn test_multiple_evictions() {
        let mut buf: RingBuffer<i32> = RingBuffer::new(2);
        buf.push(1);
        buf.push(2);
        buf.push(3);
        buf.push(4);
        buf.push(5);

        assert_eq!(buf.len(), 2);
        assert_eq!(buf.to_vec(), vec![4, 5]);
    }

    #[test]
    fn test_to_vec_rev() {
        let mut buf: RingBuffer<i32> = RingBuffer::new(5);
        buf.push(1);
        buf.push(2);
        buf.push(3);

        assert_eq!(buf.to_vec_rev(), vec![3, 2, 1]);
    }

    #[test]
    fn test_empty_buffer() {
        let buf: RingBuffer<i32> = RingBuffer::new(5);
        assert!(buf.is_empty());
        assert_eq!(buf.len(), 0);
        assert_eq!(buf.to_vec(), Vec::<i32>::new());
    }

    #[test]
    fn test_capacity_one() {
        let mut buf: RingBuffer<&str> = RingBuffer::new(1);
        buf.push("a");
        buf.push("b");
        buf.push("c");

        assert_eq!(buf.len(), 1);
        assert_eq!(buf.to_vec(), vec!["c"]);
    }
}
