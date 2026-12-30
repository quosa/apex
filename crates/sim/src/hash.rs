/// FNV-1a over raw bits. Equal hashes mean bit-identical state.
pub struct Hasher(u64);

impl Default for Hasher {
    fn default() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }
}

impl Hasher {
    pub fn u64(&mut self, value: u64) {
        for byte in value.to_le_bytes() {
            self.0 = (self.0 ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }

    pub fn f64(&mut self, value: f64) {
        self.u64(value.to_bits());
    }

    pub fn finish(&self) -> u64 {
        self.0
    }
}

/// Runs the maths the physics relies on and hashes every result.
/// All builds must agree on this before anything else can be trusted.
pub fn fingerprint(seed: u32, rounds: u32) -> u64 {
    let mut hash = Hasher::default();
    let mut x = f64::from(seed) * 1e-3;
    for _ in 0..rounds {
        let mix = libm::sin(x) + 2.0 * libm::cos(1.7 * x) + 0.1 * libm::tan(0.4 * libm::sin(x));
        x = libm::fmod(x + mix + libm::sqrt(libm::fabs(x)) + 0.5, 100.0);
        hash.f64(x);
    }
    hash.finish()
}
