use rand::Rng;
use rand::rngs::ThreadRng;

/// Random source used by role balancing.
///
/// The two operations mirror the two RNGs used by the C# implementation:
/// `Shuffle` draws raw bytes (crypto RNG) while role selection uses
/// `Random.Next(int)`.
pub trait RandomSource {
    /// Uniform raw byte, used by the byte-rejection shuffle.
    fn next_u8(&mut self) -> u8;

    /// Uniform integer in `0..upper`. `upper` must be greater than zero when
    /// a value is actually needed.
    fn next_usize(&mut self, upper: usize) -> usize;
}

/// Thread-local OS-seeded RNG for production use.
pub struct ThreadRandom {
    rng: ThreadRng,
}

impl ThreadRandom {
    pub fn new() -> Self {
        Self::default()
    }
}

impl Default for ThreadRandom {
    fn default() -> Self {
        Self {
            rng: rand::thread_rng(),
        }
    }
}

impl RandomSource for ThreadRandom {
    fn next_u8(&mut self) -> u8 {
        self.rng.r#gen()
    }

    fn next_usize(&mut self, upper: usize) -> usize {
        // Callers guard against an empty range. Keep the zero case sane so a
        // misuse cannot panic inside rand.
        if upper == 0 {
            return 0;
        }
        self.rng.gen_range(0..upper)
    }
}
