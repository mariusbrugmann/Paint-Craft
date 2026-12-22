//! Splits work on rows over the processor's cores.

fn workers() -> usize {
    match std::thread::available_parallelism() {
        Ok(n) => n.get().min(16),
        Err(_) => 1,
    }
}

/// Calls `f(y, row)` for each row of `out`, on several threads if there's enough to do.
pub fn rows<F: Fn(usize, &mut [u32]) + Sync>(out: &mut [u32], width: usize, f: F) {
    if width == 0 {
        return;
    }
    let height = out.len() / width;
    let n = if out.len() < 60_000 { 1 } else { workers() };
    if n < 2 {
        for (y, row) in out.chunks_mut(width).enumerate() {
            f(y, row);
        }
        return;
    }
    let band = (height + n - 1) / n;
    let f = &f;
    std::thread::scope(|s| {
        for (i, part) in out.chunks_mut(band * width).enumerate() {
            s.spawn(move || {
                for (k, row) in part.chunks_mut(width).enumerate() {
                    f(i * band + k, row);
                }
            });
        }
    });
}
