use std::time::{Duration, Instant};

#[derive(Default)]
pub struct LineBuffer {
    bytes: Vec<u8>,
    after_cr: bool,
    last: Option<Instant>,
}
impl LineBuffer {
    pub fn push(&mut self, bytes: &[u8]) -> Vec<Vec<u8>> {
        let mut lines = Vec::new();
        if !bytes.is_empty() {
            self.last = Some(Instant::now());
        }
        for &b in bytes {
            if b == b'\n' && self.after_cr {
                self.after_cr = false;
                continue;
            }
            self.after_cr = b == b'\r';
            if b == b'\r' || b == b'\n' {
                lines.push(std::mem::take(&mut self.bytes));
            } else {
                self.bytes.push(b);
                // Bound newline-free binary streams as well as the line ring.
                if self.bytes.len() >= 16384 {
                    lines.push(std::mem::take(&mut self.bytes));
                }
            }
        }
        lines
    }
    pub fn flush(&mut self, force: bool) -> Option<Vec<u8>> {
        if !self.bytes.is_empty()
            && (force
                || self
                    .last
                    .is_some_and(|t| t.elapsed() >= Duration::from_millis(200)))
        {
            Some(std::mem::take(&mut self.bytes))
        } else {
            None
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stale_flush_and_binary_bound() {
        let mut b = LineBuffer::default();
        b.push(b"pending");
        assert!(b.flush(false).is_none());
        b.last = Some(Instant::now() - Duration::from_secs(1));
        assert_eq!(b.flush(false), Some(b"pending".to_vec()));
        assert_eq!(b.push(&vec![255; 16384])[0].len(), 16384);
    }
    #[test]
    fn partial_and_mixed_endings() {
        let mut b = LineBuffer::default();
        assert!(b.push(b"part").is_empty());
        assert_eq!(b.push(b"ial\r"), vec![b"partial".to_vec()]);
        assert_eq!(
            b.push(b"\na\nb\rc\r\ntail"),
            vec![b"a".to_vec(), b"b".to_vec(), b"c".to_vec()]
        );
        assert_eq!(b.flush(true), Some(b"tail".to_vec()));
    }
    #[test]
    fn empty_lines() {
        assert_eq!(
            LineBuffer::default().push(b"\n\r\n"),
            vec![Vec::<u8>::new(), Vec::new()]
        );
    }
    #[test]
    fn empty_read_does_not_delay_partial_line_after_crlf() {
        let mut buffer = LineBuffer::default();
        assert_eq!(buffer.push(b"first\r\nsecond"), vec![b"first".to_vec()]);
        buffer.last = Some(Instant::now() - Duration::from_secs(1));
        assert!(buffer.push(b"").is_empty());
        assert_eq!(buffer.flush(false), Some(b"second".to_vec()));
    }
}
