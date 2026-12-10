//! Vertices that share a position: `remap` names the first vertex at each position, `wedge` links
//! all vertices at one position into a cycle (seams split one position into several vertices).

/// Teschner et al.'s spatial hash primes, as meshoptimizer uses them.
const HASH_PRIMES: [u32; 3] = [73856093, 19349663, 83492791];
const NEGATIVE_ZERO_BITS: u32 = 0x8000_0000;

pub(crate) struct Weld {
    pub remap: Vec<u32>,
    pub wedge: Vec<u32>,
}

fn position_hash(position: &[f32; 3]) -> u32 {
    let mut hash = 0;
    for (value, prime) in position.iter().zip(HASH_PRIMES) {
        let bits = value.to_bits();
        let mut key = if bits == NEGATIVE_ZERO_BITS { 0 } else { bits };
        // Integer coordinates leave the low bits empty; folding high bits in spreads them.
        key ^= key >> 17;
        hash ^= key.wrapping_mul(prime);
    }
    hash
}

/// Smallest power of two at least 1.25 times `count`.
fn bucket_count(count: usize) -> usize {
    let mut buckets = 1;
    while buckets < count + count / 4 {
        buckets *= 2;
    }
    buckets
}

pub(crate) fn weld(positions: &[[f32; 3]]) -> Weld {
    let buckets = bucket_count(positions.len());
    let mask = buckets - 1;
    let mut table = vec![u32::MAX; buckets];
    let mut remap = vec![0u32; positions.len()];
    for (index, position) in positions.iter().enumerate() {
        let mut bucket = position_hash(position) as usize & mask;
        // Quadratic probing until an empty bucket or one holding the same position.
        for probe in 0..=mask {
            let item = table[bucket];
            if item == u32::MAX || positions[item as usize] == *position {
                break;
            }
            bucket = (bucket + probe + 1) & mask;
        }
        if table[bucket] == u32::MAX {
            table[bucket] = index as u32;
        }
        remap[index] = table[bucket];
    }
    let mut wedge: Vec<u32> = (0..positions.len() as u32).collect();
    for index in 0..positions.len() {
        let first = remap[index] as usize;
        if first != index {
            wedge[index] = wedge[first];
            wedge[first] = index as u32;
        }
    }
    Weld { remap, wedge }
}
