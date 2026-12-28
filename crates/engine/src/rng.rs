use balance::RandomSource;
use lang::RandomIndex;
use serde::{Deserialize, Serialize};

/// Deterministic, serializable PRNG (splitmix64) stored inside the game state.
///
/// The Cloudflare Durable Object must be able to hibernate and resume, so the
/// engine never relies on an external thread-local RNG.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct GameRng {
    state: u64,
}

impl GameRng {
    pub const fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    pub fn next_usize(&mut self, upper: usize) -> usize {
        if upper <= 1 {
            return 0;
        }
        (self.next_u64() % upper as u64) as usize
    }

    /// True with probability `percent / 100`.
    pub fn chance(&mut self, percent: u32) -> bool {
        (self.next_u64() % 100) < u64::from(percent)
    }

    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        for index in (1..items.len()).rev() {
            let swap = self.next_usize(index + 1);
            items.swap(index, swap);
        }
    }
}

impl RandomSource for GameRng {
    fn next_u8(&mut self) -> u8 {
        self.next_u64() as u8
    }

    fn next_usize(&mut self, upper: usize) -> usize {
        GameRng::next_usize(self, upper)
    }
}

impl RandomIndex for GameRng {
    fn next_index(&mut self, upper: usize) -> usize {
        GameRng::next_usize(self, upper)
    }
}

/// Stable FNV-1a hash used to seed a game from its id and metadata.
pub fn seed_from_game(id: &str, chat_id: i64, now: i64) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in id.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    for value in chat_id.to_le_bytes().into_iter().chain(now.to_le_bytes()) {
        hash ^= u64::from(value);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// 22-character URL/callback-safe id made from two mixed 64-bit words.
pub fn generate_game_id(seed: u64) -> String {
    const ALPHABET: &[u8; 62] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
    let mut rng = GameRng::new(seed);
    let a = rng.next_u64();
    let b = rng.next_u64();
    let mut out = String::with_capacity(22);
    for chunk in [a, b] {
        let mut value = chunk;
        for _ in 0..11 {
            out.push(char::from(ALPHABET[(value % 62) as usize]));
            value /= 62;
        }
    }
    out
}
