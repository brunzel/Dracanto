//! Waiting for the pictures of Video4Linux. The stream of `v4l` gives its last
//! buffer back and takes the next one in a single call, which must not be made
//! twice for one buffer. So the wait comes before it.

use std::io::{self, ErrorKind};
use std::time::Duration;

/// A stream that was started with all its buffers in the driver.
pub(super) trait Buffers {
    /// Whether a picture came within this time.
    fn ready(&mut self, wait: Duration) -> io::Result<bool>;
    /// Take a buffer from the driver. Its picture cannot be seen.
    fn take(&mut self) -> io::Result<()>;
    /// Give back the buffer that was taken last, and take the next one.
    fn exchange(&mut self) -> io::Result<Vec<u8>>;
}

pub(super) struct Reader<B> {
    buffers: B,
    /// A buffer is here and not in the driver.
    held: bool,
}

impl<B: Buffers> Reader<B> {
    pub fn new(buffers: B) -> Self {
        Self {
            buffers,
            held: false,
        }
    }

    /// The next picture. `None` if none came within `wait`, and once at the
    /// beginning.
    pub fn next(&mut self, wait: Duration) -> io::Result<Option<Vec<u8>>> {
        match self.buffers.ready(wait) {
            Ok(true) => {}
            Ok(false) => return Ok(None),
            Err(error) if error.kind() == ErrorKind::Interrupted => return Ok(None),
            Err(error) => return Err(error),
        }
        // If the exchange fails, its first half has happened.
        let result = if std::mem::take(&mut self.held) {
            self.buffers.exchange().map(Some)
        } else {
            self.buffers.take().map(|()| None)
        };
        match result {
            Ok(picture) => {
                self.held = true;
                Ok(picture)
            }
            Err(error) if [ErrorKind::WouldBlock, ErrorKind::TimedOut].contains(&error.kind()) => {
                // A driver that promises pictures without having any must not
                // take a whole processor.
                std::thread::sleep(Duration::from_millis(5));
                Ok(None)
            }
            Err(error) => Err(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    /// Refuses a buffer that it already has, as the kernel does.
    struct Driver {
        buffers: usize,
        inside: usize,
        polls: VecDeque<io::Result<bool>>,
        takes: VecDeque<Option<ErrorKind>>,
    }

    impl Driver {
        fn reader(polls: Vec<io::Result<bool>>, takes: Vec<Option<ErrorKind>>) -> Reader<Self> {
            Reader::new(Self {
                buffers: 4,
                inside: 4,
                polls: polls.into(),
                takes: takes.into(),
            })
        }
    }

    impl Buffers for Driver {
        fn ready(&mut self, _wait: Duration) -> io::Result<bool> {
            self.polls.pop_front().unwrap_or(Ok(true))
        }

        fn take(&mut self) -> io::Result<()> {
            if let Some(Some(error)) = self.takes.pop_front() {
                return Err(error.into());
            }
            self.inside -= 1;
            Ok(())
        }

        fn exchange(&mut self) -> io::Result<Vec<u8>> {
            if self.inside == self.buffers {
                return Err(ErrorKind::InvalidInput.into());
            }
            self.inside += 1;
            self.take().map(|()| vec![1])
        }
    }

    #[test]
    fn pauses_between_pictures_never_return_a_buffer_twice() {
        let polls = vec![Ok(false), Ok(true), Ok(false), Ok(false), Ok(true)];
        let mut reader = Driver::reader(polls, Vec::new());
        let pictures: Vec<_> = (0..7)
            .map(|_| reader.next(Duration::ZERO).unwrap().is_some())
            .collect();
        // The first buffer is only taken out.
        assert_eq!(pictures, [false, false, false, false, true, true, true]);
        assert_eq!(reader.buffers.inside, 3);
    }

    #[test]
    fn an_exchange_that_fails_halfway_goes_on_with_the_second_half() {
        let takes = vec![None, Some(ErrorKind::WouldBlock), Some(ErrorKind::TimedOut)];
        let mut reader = Driver::reader(Vec::new(), takes);
        let pictures: Vec<_> = (0..5)
            .map(|_| reader.next(Duration::ZERO).unwrap().is_some())
            .collect();
        assert_eq!(pictures, [false, false, false, false, true]);
    }

    #[test]
    fn a_signal_is_no_error_and_a_lost_device_is_one() {
        let polls = vec![
            Err(ErrorKind::Interrupted.into()),
            Err(ErrorKind::NotFound.into()),
        ];
        let mut reader = Driver::reader(polls, vec![Some(ErrorKind::BrokenPipe)]);
        assert!(reader.next(Duration::ZERO).unwrap().is_none());
        assert!(reader.next(Duration::ZERO).is_err());
        assert!(reader.next(Duration::ZERO).is_err());
    }
}
