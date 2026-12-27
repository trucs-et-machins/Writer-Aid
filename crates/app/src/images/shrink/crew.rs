//! Who fills the rows of a pass: the calling thread and a few helpers, each taking the next band
//! of rows until none is left. A row depends on the source only, so the bytes are the same for
//! any number of threads.

use std::slice::ChunksMut;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};
use std::thread;

use super::super::Refusal;

/// The most threads one picture is shrunk with, the calling one included.
const MOST_THREADS: usize = 4;
/// Source samples below which the calling thread works alone.
const ALONE_BELOW: usize = 1 << 20;
/// Stack of a helper; a row needs very little.
const HELPER_STACK: usize = 256 * 1024;
/// The most rows of one band, so the calling thread reports often.
const MOST_ROWS: usize = 16;

/// Computes one row: its index and its bytes to fill.
pub(super) type Work<'a> = dyn Fn(usize, &mut [u8]) -> Result<(), Refusal> + Sync + 'a;

/// The threads of one shrink.
#[derive(Clone, Copy, Debug)]
pub(super) struct Crew {
    /// Threads in all, the calling one included.
    pub(super) threads: usize,
    /// Stack size of each helper, in bytes.
    pub(super) stack: usize,
}

/// The rows not taken yet, in bands.
type Bands<'a> = Mutex<std::iter::Enumerate<ChunksMut<'a, u8>>>;

/// What every thread of a pass shares.
struct Pass<'a> {
    bands: Bands<'a>,
    /// Bytes of one row.
    row: usize,
    /// Rows of one band.
    band: usize,
    work: &'a Work<'a>,
    done: AtomicUsize,
}

impl Crew {
    /// The crew for a source of `samples` bytes: alone for a small one, else one thread per
    /// core up to [`MOST_THREADS`].
    pub(super) fn for_source(samples: usize) -> Self {
        let threads = if samples < ALONE_BELOW {
            1
        } else {
            thread::available_parallelism().map_or(1, |cores| cores.get().min(MOST_THREADS))
        };
        Self {
            threads,
            stack: HELPER_STACK,
        }
    }

    /// Fills `out`, rows of `row` bytes, with `work`. `told` hears the rows done so far, from
    /// the calling thread only. A helper that cannot start leaves its share to the others.
    ///
    /// # Errors
    ///
    /// Returns the refusal of a row that failed; [`Refusal::Unreadable`] if a helper panicked.
    pub(super) fn fill(
        self,
        out: &mut [u8],
        row: usize,
        work: &Work<'_>,
        told: &dyn Fn(usize),
    ) -> Result<(), Refusal> {
        let rows = out.len().checked_div(row).unwrap_or(0);
        if rows == 0 {
            return Ok(());
        }
        let threads = self.threads.clamp(1, rows);
        let band = (rows / threads / 8).clamp(1, MOST_ROWS);
        let pass = Pass {
            bands: Mutex::new(out.chunks_mut(row * band).enumerate()),
            row,
            band,
            work,
            done: AtomicUsize::new(0),
        };
        thread::scope(|scope| {
            let helpers: Vec<_> = (1..threads)
                .filter_map(|_helper| {
                    thread::Builder::new()
                        .stack_size(self.stack)
                        .spawn_scoped(scope, || pass.share(&|_rows| {}))
                        .ok()
                })
                .collect();
            let mut all = pass.share(told);
            for helper in helpers {
                let share = helper.join().unwrap_or(Err(Refusal::Unreadable));
                all = all.and(share);
            }
            all
        })?;
        told(rows);
        Ok(())
    }
}

impl<'a> Pass<'a> {
    /// Takes bands and fills them until none is left.
    fn share(&self, told: &dyn Fn(usize)) -> Result<(), Refusal> {
        while let Some((index, band)) = self.next() {
            let mut rows = 0;
            for line in band.chunks_mut(self.row) {
                (self.work)(index * self.band + rows, line)?;
                rows += 1;
            }
            told(self.done.fetch_add(rows, Ordering::Relaxed) + rows);
        }
        Ok(())
    }

    /// The next band and its number; the bands are locked only while it is taken.
    fn next(&self) -> Option<(usize, &'a mut [u8])> {
        self.bands
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .next()
    }
}
